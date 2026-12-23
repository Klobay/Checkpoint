//! A game's named saves: list, add, rename, delete and switch.

use std::path::PathBuf;
use std::sync::Arc;

use checkpoint_core::archive::{ArchiveGame, ArchiveReader};
use checkpoint_core::detect::SaveSet;
use checkpoint_core::library::{self, ActivityKind};
use checkpoint_core::paths::PathContext;
use checkpoint_core::switch::{self, SwitchOutcome, SwitchRequest};
use checkpoint_core::vault::{BackupKind, BackupRequest, Slot};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use crate::state::{emit_progress, AppState};

type S<'a> = State<'a, Arc<AppState>>;
type R<T> = Result<T, String>;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> R<T> + Send + 'static) -> R<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

fn e2s(e: impl ToString) -> String {
    e.to_string()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveView {
    pub id: String,
    pub name: String,
    pub created: DateTime<Utc>,
    /// The save that is in the game's folder now.
    pub active: bool,
    /// When its newest backup was made.
    pub updated: Option<DateTime<Utc>>,
    pub size: u64,
    pub versions: usize,
    pub latest_id: Option<String>,
}

/// Where a new save's files come from.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SaveSource {
    /// A copy of what is in the game's save folder now.
    Current,
    /// Files or folders on this PC.
    Files { paths: Vec<PathBuf> },
    /// A `.checkpoint` archive.
    Archive { path: PathBuf },
}

fn game_of(st: &AppState, key: &str) -> R<library::ScannedGame> {
    st.find_scanned(key).ok_or_else(|| "This game is no longer in the library. Scan again.".to_string())
}

pub fn archive_game(g: &library::ScannedGame) -> ArchiveGame {
    ArchiveGame {
        key: g.info.key.clone(),
        title: g.info.title.clone(),
        steam: g.steam_id,
        gog: (g.info.store == library::Store::Gog).then(|| g.info.store_id.as_deref().and_then(|s| s.parse().ok())).flatten(),
    }
}

impl AppState {
    pub fn saves_of(&self, key: &str) -> R<Vec<SaveView>> {
        let vault = self.vault()?;
        let state = vault.slots(key).map_err(e2s)?;
        let entries: Vec<_> = vault.list().map_err(e2s)?.into_iter().filter(|e| e.game_key == key).collect();
        let mut out: Vec<SaveView> = state
            .slots
            .iter()
            .map(|s| {
                let mine: Vec<_> = entries.iter().filter(|e| e.slot == s.id && e.kind != BackupKind::Safety).collect();
                SaveView {
                    id: s.id.clone(),
                    name: s.name.clone(),
                    created: s.created,
                    active: s.id == state.active,
                    updated: mine.first().map(|e| e.created),
                    size: mine.first().map(|e| e.size).unwrap_or(0),
                    versions: mine.len(),
                    latest_id: mine.first().map(|e| e.id.clone()),
                }
            })
            .collect();
        out.sort_by_key(|s| !s.active);
        Ok(out)
    }

    /// The game of this PC a backup file is of, and how it was recognised.
    pub fn identify(&self, game: &ArchiveGame) -> Option<(String, &'static str)> {
        let md = self.manifest();
        let by = |key: Option<&str>, how: &'static str| key.map(|k| (k.to_string(), how));
        // A custom or unknown game is known by its own key if it's in the library.
        by(md.manifest.games.contains_key(&game.key).then_some(game.key.as_str()), "key")
            .or_else(|| by(game.steam.and_then(|id| md.index.by_steam(id)), "steam"))
            .or_else(|| by(game.gog.and_then(|id| md.index.by_gog(id)), "gog"))
            .or_else(|| by(md.index.by_title(&game.title), "title"))
            .or_else(|| self.find_scanned(&game.key).map(|g| (g.info.key, "key")))
    }

    /// How game `key` is written down in a backup made on this PC.
    pub fn game_here(&self, key: &str) -> ArchiveGame {
        self.find_scanned(key).map(|g| archive_game(&g)).unwrap_or_else(|| ArchiveGame {
            key: key.into(),
            title: self.title_for(key).unwrap_or_else(|| key.to_string()),
            steam: self.steam_id(key),
            gog: None,
        })
    }

    pub fn create_save(&self, app: &AppHandle, key: &str, name: &str, source: SaveSource) -> R<Slot> {
        let vault = self.vault()?;
        // Check the source before creating anything.
        enum Plan {
            Current,
            Files(checkpoint_core::detect::SaveSet, library::ScannedGame),
            Archive(PathBuf),
        }
        let plan = match source {
            SaveSource::Current => Plan::Current,
            SaveSource::Files { paths } => {
                let game = game_of(self, key)?;
                let live = self.fresh_saves(&game);
                let set = checkpoint_core::import_files::saves_from_files(&live, &paths).map_err(e2s)?;
                Plan::Files(set, game)
            }
            SaveSource::Archive { path } => {
                let m = ArchiveReader::open(&path).map_err(e2s)?.manifest;
                if m.game.key != key && self.identify(&m.game).is_none_or(|(k, _)| k != key) {
                    return Err(format!("This file holds saves of {}, not this game.", m.game.title));
                }
                Plan::Archive(path)
            }
        };
        let slot = vault.create_slot(key, name).map_err(e2s)?;
        let result = match plan {
            Plan::Current => self.backup_into(app, key, None, BackupKind::Manual, Some(slot.id.clone())).map(|_| ()),
            Plan::Files(set, game) => {
                let _w = self.working();
                vault
                    .backup(
                        BackupRequest {
                            game: archive_game(&game),
                            saves: &set,
                            label: Some("Added from files".into()),
                            kind: BackupKind::Imported,
                            machine: self.platform.machine_name(),
                            store: game.info.store.as_str().into(),
                            registry: None,
                            slot: Some(slot.id.clone()),
                            while_playing: false,
                        },
                        &mut |done, total| emit_progress(app, "backup", done, total.max(1), &slot.name),
                    )
                    .map(|_| ())
                    .map_err(e2s)
            }
            Plan::Archive(path) => {
                let _w = self.working();
                vault.import_as(&path, &self.game_here(key), &slot.id).map(|_| ()).map_err(e2s)
            }
        };
        if let Err(e) = result {
            let _ = vault.delete_slot(key, &slot.id);
            return Err(e);
        }
        Ok(slot)
    }

    pub fn switch_save(&self, app: &AppHandle, key: &str, to: &str) -> R<SwitchOutcome> {
        let vault = self.vault()?;
        let scanned = self.find_scanned(key);
        let title = scanned.as_ref().map(|g| g.info.title.clone()).unwrap_or_else(|| key.to_string());
        if let Some(g) = &scanned {
            if g.info.store == library::Store::Xbox {
                return Err(format!(
                    "Switching saves isn't available for {title}. Xbox app games keep their saves in a protected \
                     place that Checkpoint can't swap safely. Backups still work."
                ));
            }
            self.not_while_running(key, "switch")?;
        }
        let _w = self.working();
        let live = scanned.as_ref().map(|g| self.fresh_saves(g)).unwrap_or_default();
        // Know which save the folder holds before keeping its progress.
        if let Some(g) = &scanned {
            if self.reconcile(&vault, g, &live) == crate::autocheck::Reconciled::Review {
                return Err(crate::autocheck::review_message(&title));
            }
        }
        let ctx = self.restore_context(key);
        let request = self.switch_request(key, to, &live, &ctx);
        let progress = &mut |done, total: u64| emit_progress(app, "switch", done, total.max(1), &title);
        let result = switch::switch(&vault, self.platform.as_ref(), request, progress);
        drop(_w);
        let names = vault.slots(key).map(|s| s.slots).unwrap_or_default();
        let name = |id: &str| names.iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default();
        match &result {
            Ok(out) => {
                self.thin(&vault, key, &title);
                self.settle(key);
                self.activity(
                    ActivityKind::Restore,
                    &format!("{title} switched to {}", name(&out.to)),
                    &format!("Progress in {} kept · {} files written", name(&out.from), out.written),
                    true,
                );
            }
            Err(e) => self.activity(ActivityKind::Error, &format!("Switching {title} failed"), &e.to_string(), false),
        }
        result.map_err(e2s)
    }

    fn switch_request<'a>(&self, key: &str, to: &str, live: &'a SaveSet, ctx: &'a PathContext) -> SwitchRequest<'a> {
        SwitchRequest {
            game: self.game_here(key),
            live,
            ctx,
            store: self.find_scanned(key).map_or("local", |g| g.info.store.as_str()).to_string(),
            machine: self.platform.machine_name(),
            registry: self.export_registry(&live.registry_keys),
            to: to.into(),
        }
    }

    /// Finish switches that were cut off by a power cut or a crash. One that can't be
    /// finished is shown to the user as files to look at.
    pub fn finish_switches(&self, app: &AppHandle) {
        let Ok(vault) = self.vault() else { return };
        for key in vault.unfinished().unwrap_or_default() {
            if self.not_while_running(&key, "try again").is_err() {
                continue;
            }
            let _w = self.working();
            let live = self.find_scanned(&key).map(|g| self.fresh_saves(&g)).unwrap_or_default();
            let ctx = self.restore_context(&key);
            let title = self.title_for(&key).unwrap_or_else(|| key.clone());
            let progress = &mut |done, total: u64| emit_progress(app, "switch", done, total.max(1), &title);
            match switch::finish(&vault, self.platform.as_ref(), self.switch_request(&key, "", &live, &ctx), progress) {
                Ok(None) => {}
                Ok(Some(_)) => {
                    self.settle(&key);
                    self.activity(ActivityKind::Restore, &format!("{title}: switch finished"), "It was cut off the last time Checkpoint ran.", true);
                }
                Err(e) => {
                    let _ = vault.mark_unfinished(&key, None);
                    let _ = vault.set_review(&key, true);
                    self.activity(ActivityKind::Error, &format!("Switching {title} was cut off"), &e.to_string(), false);
                }
            }
        }
    }
}

fn changed(app: &AppHandle) {
    let _ = app.emit("library-updated", ());
}

#[tauri::command]
pub async fn list_saves(state: S<'_>, game_key: String) -> R<Vec<SaveView>> {
    let st = state.inner().clone();
    blocking(move || st.saves_of(&game_key)).await
}

#[tauri::command]
pub async fn create_save(app: AppHandle, state: S<'_>, game_key: String, name: String, source: SaveSource) -> R<Slot> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = blocking(move || st.create_save(&a, &game_key, &name, source)).await;
    changed(&app);
    r
}

#[tauri::command]
pub async fn rename_save(app: AppHandle, state: S<'_>, game_key: String, save_id: String, name: String) -> R<()> {
    let st = state.inner().clone();
    let r = blocking(move || st.vault()?.rename_slot(&game_key, &save_id, &name).map_err(e2s)).await;
    changed(&app);
    r
}

#[tauri::command]
pub async fn delete_save(app: AppHandle, state: S<'_>, game_key: String, save_id: String) -> R<()> {
    let st = state.inner().clone();
    let r = blocking(move || {
        let _w = st.working();
        st.vault()?.delete_slot(&game_key, &save_id).map_err(e2s)
    })
    .await;
    changed(&app);
    r
}

#[tauri::command]
pub async fn switch_save(app: AppHandle, state: S<'_>, game_key: String, save_id: String) -> R<SwitchOutcome> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = blocking(move || st.switch_save(&a, &game_key, &save_id)).await;
    changed(&app);
    r
}
