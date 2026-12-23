//! Keeps automatic backups from storing files under the wrong save.
//!
//! After a switch, a launcher's cloud sync (or another PC) can put different files
//! in the save folder. Before any backup into "the save being played", Checkpoint
//! checks what the folder holds:
//! - exactly another save's newest backup: that save becomes "playing now";
//! - new files the game didn't write (it hasn't run since the switch): the user
//!   is asked which save they belong to ("Needs a look");
//! - otherwise it is progress in the save being played, and is backed up.

use std::sync::Arc;

use checkpoint_core::autosave::{self, AutoAction};
use checkpoint_core::detect::{steam, SaveSet};
use checkpoint_core::library::{ActivityKind, ScannedGame};
use checkpoint_core::vault::{BackupKind, SwitchMark, Vault};
use serde::Deserialize;
use tauri::{AppHandle, Emitter, State};

use crate::state::AppState;

/// What a backup into the save being played may do now.
#[derive(Debug, PartialEq, Eq)]
pub enum Reconciled {
    /// Back up: the folder holds progress in the save being played.
    Ready,
    /// Nothing new to store.
    UpToDate,
    /// Waiting for the user to say which save the files belong to.
    Review,
}

pub fn review_message(title: &str) -> String {
    format!(
        "Checkpoint found files in {title}'s save folder that it can't match to one of your saves. Choose which \
         save they belong to (at the top of {title}'s page), then try again."
    )
}

impl AppState {
    /// The game ran after the switch `mark`: seen running, or Steam says so.
    fn played_since(&self, game: &ScannedGame, mark: &SwitchMark) -> bool {
        mark.played
            || game.steam_id.is_some_and(|id| {
                steam::steam_root(self.platform.as_ref())
                    .and_then(|root| steam::last_played(&root, &id.to_string()))
                    .is_some_and(|t| t > mark.at)
            })
    }

    /// Decide what the files in `saves` are, and act on it. Call with the work lock held.
    pub fn reconcile(&self, vault: &Vault, game: &ScannedGame, saves: &SaveSet) -> Reconciled {
        let key = &game.info.key;
        let title = &game.info.title;
        let Ok(state) = vault.slots(key) else { return Reconciled::Ready };
        // Cut off halfway through a switch, the folder is a mix of two saves until it is finished.
        if state.review || state.unfinished.is_some() {
            return Reconciled::Review;
        }
        let played = state.switched.as_ref().is_some_and(|m| self.played_since(game, m));
        match autosave::decide(vault, key, saves, played) {
            Ok(AutoAction::Nothing) => Reconciled::UpToDate,
            Ok(AutoAction::Backup) => match autosave::claimed_by(vault, key, saves) {
                // Another save's files came back (a game's or launcher's cloud): storing
                // them would overwrite the save being played with someone else's progress.
                Ok(Some(other)) => {
                    let name = |id: &str| state.slots.iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default();
                    let (active, other) = (name(&state.active), name(&other));
                    let _ = vault.set_review(key, true);
                    let _ = vault.mark_cloud_replaced(key);
                    self.activity(
                        ActivityKind::Error,
                        &format!("Which save is {title}?"),
                        &format!(
                            "{title}'s save folder holds mostly {other}'s files, but {active} is the save being played. \
                             A cloud (the game's or the launcher's) probably put {other} back. Nothing was stored, so \
                             {active} is safe. Open {title} in Checkpoint and choose which save the files belong to."
                        ),
                        false,
                    );
                    Reconciled::Review
                }
                _ => Reconciled::Ready,
            },
            Err(_) => Reconciled::Ready,
            Ok(AutoAction::Recognised(id)) => {
                let name = state.slots.iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default();
                let _ = vault.set_active(key, &id);
                let _ = vault.clear_switch(key);
                self.activity(
                    ActivityKind::Scan,
                    &format!("{title}: playing {name}"),
                    &format!(
                        "The save folder holds {name} exactly as it was backed up, probably put back by Steam Cloud \
                         or another PC. Checkpoint now shows {name} as the save you're playing."
                    ),
                    true,
                );
                Reconciled::UpToDate
            }
            Ok(AutoAction::Review) => {
                let active = state.slots.iter().find(|s| s.id == state.active).map(|s| s.name.clone()).unwrap_or_default();
                let _ = vault.set_review(key, true);
                self.activity(
                    ActivityKind::Error,
                    &format!("Which save is {title}?"),
                    &format!(
                        "The save folder changed after you switched to {active}, but {title} hasn't run since, so \
                         the files probably came from Steam Cloud or another PC. Open {title} in Checkpoint and \
                         choose which save they belong to. Nothing was overwritten."
                    ),
                    false,
                );
                Reconciled::Review
            }
        }
    }

    /// Reconcile one game now (takes the work lock).
    pub fn reconcile_key(&self, key: &str) -> Option<Reconciled> {
        let game = self.find_scanned(key)?;
        let vault = self.vault().ok()?;
        let _w = self.working();
        let saves = self.fresh_saves(&game);
        Some(self.reconcile(&vault, &game, &saves))
    }

    /// The user said which save the files in the folder belong to.
    pub fn resolve_review(&self, app: &AppHandle, key: &str, choice: ReviewChoice) -> Result<String, String> {
        let vault = self.vault()?;
        let (id, created) = match choice {
            ReviewChoice::Save { id } => (id, false),
            ReviewChoice::New { name } => (vault.create_slot(key, &name).map_err(|e| e.to_string())?.id, true),
        };
        let stored = self.backup_into(app, key, Some("Found in the save folder".into()), BackupKind::Manual, Some(id.clone()));
        if let Err(e) = stored {
            if created {
                let _ = vault.delete_slot(key, &id);
            }
            return Err(e);
        }
        vault.set_active(key, &id).map_err(|e| e.to_string())?;
        vault.clear_switch(key).map_err(|e| e.to_string())?;
        vault.set_review(key, false).map_err(|e| e.to_string())?;
        let name = vault.slots(key).ok().and_then(|s| s.slots.into_iter().find(|s| s.id == id)).map(|s| s.name).unwrap_or_default();
        Ok(name)
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ReviewChoice {
    /// The files are progress in this save.
    Save { id: String },
    /// Keep them as a new save with this name.
    New { name: String },
}

#[tauri::command]
pub async fn resolve_review(app: AppHandle, state: State<'_, Arc<AppState>>, game_key: String, choice: ReviewChoice) -> Result<String, String> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || st.resolve_review(&a, &game_key, choice))
        .await
        .map_err(|e| e.to_string())?;
    let _ = app.emit("library-updated", ());
    r
}
