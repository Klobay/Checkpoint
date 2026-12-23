//! Play sessions, however the game was started: a game is played while a program from
//! its install folder runs. When a session ends, the progress is stored in the save
//! being played ("Playing now").
//!
//! Running programs are checked every 5 seconds while a game is being played or Play
//! was just pressed, otherwise every 15 seconds.
//!
//! For the first minutes of a session, the save folder is watched: a cloud (the game's
//! own, like Xbox, or its launcher's) can put back a save the player switched away from.
//! The player is told at once, so they can quit before playing in the wrong save.

use std::sync::Arc;
use std::time::{Duration, Instant};

use checkpoint_core::autosave;
use checkpoint_core::detect::SaveSet;
use checkpoint_core::library::{ActivityKind, Store};
use checkpoint_core::sessions::{due, running_games, SessionEvent};
use checkpoint_core::vault::{exact_state, fingerprint, BackupKind, BackupRequest};
use chrono::{DateTime, Utc};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::autocheck::Reconciled;
use crate::saves::archive_game;
use crate::state::AppState;

const FAST_POLL: Duration = Duration::from_secs(5);
const IDLE_POLL: Duration = Duration::from_secs(15);
/// How long to wait when a running game was saving just as its backup was due.
const TRY_AGAIN: Duration = Duration::from_secs(60);
/// How long Play waits for the game to show up before going back to normal.
pub const PLAY_WAIT: Duration = Duration::from_secs(180);
/// How long after a game starts its save folder is watched (see [`CloudWatch`]).
const CLOUD_WATCH: Duration = Duration::from_secs(180);

/// A game that just started, and what its save folder held when last looked at.
pub struct CloudWatch {
    since: Instant,
    fingerprint: String,
}

/// How long the files of a running game must stay the same before they are backed up.
const SETTLE: Duration = Duration::from_secs(3);

/// Backups of one game while it runs.
#[derive(Default)]
pub struct PlayBackup {
    last: Option<DateTime<Utc>>,
    /// The game was saving at that moment: try again from then on.
    again: Option<Instant>,
    /// A failure was already noted in this session.
    reported: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionSaved {
    title: String,
    save: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionFailed {
    title: String,
    error: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CloudReplaced {
    title: String,
    /// The save being played.
    played: String,
    /// The save whose files came back.
    other: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SavesSuggested {
    title: String,
}

pub fn start(app: AppHandle, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        let mut last_poll: Option<Instant> = None;
        loop {
            let busy = state.sessions.lock().unwrap().any_open() || state.play_waiting();
            if busy || last_poll.map_or(true, |t| t.elapsed() >= IDLE_POLL) {
                last_poll = Some(Instant::now());
                let (a, st) = (app.clone(), state.clone());
                let _ = tauri::async_runtime::spawn_blocking(move || st.poll_sessions(&a)).await;
            }
            tokio::time::sleep(FAST_POLL).await;
        }
    });
}

impl AppState {
    /// Play was pressed less than [`PLAY_WAIT`] ago and the game hasn't shown up yet.
    pub fn play_waiting(&self) -> bool {
        let mut pending = self.play_pending.lock().unwrap();
        if pending.as_ref().is_some_and(|(_, at)| at.elapsed() >= PLAY_WAIT) {
            *pending = None;
        }
        pending.is_some()
    }

    fn poll_sessions(&self, app: &AppHandle) {
        let games: Vec<(String, std::path::PathBuf)> = self
            .scanned
            .lock()
            .unwrap()
            .iter()
            .filter(|g| g.info.store != Store::SavesOnly)
            .map(|g| (g.info.key.clone(), g.info.install_dir.clone()))
            .collect();
        let running = running_games(&self.platform.running_programs(), &games);
        let events = self.sessions.lock().unwrap().update(chrono::Utc::now(), &running);
        self.watch_clouds(app);
        self.back_up_running(app, &running);
        if events.is_empty() {
            return;
        }
        let vault = self.vault().ok();
        for event in events {
            match event {
                SessionEvent::Started(key) => {
                    let mut pending = self.play_pending.lock().unwrap();
                    if pending.as_ref().is_some_and(|(k, _)| *k == key) {
                        *pending = None;
                    }
                    drop(pending);
                    // Files written from now on come from playing (see `autocheck`).
                    if let Some(v) = &vault {
                        let _ = v.mark_played(&key);
                    }
                    self.start_cloud_watch(app, &key);
                }
                SessionEvent::Ended { key, start, end } => {
                    self.cloud_watch.lock().unwrap().remove(&key);
                    self.play_backups.lock().unwrap().remove(&key);
                    if let Some(v) = &vault {
                        let _ = v.record_session(&key, start, end);
                    }
                    let mut playtime = self.store.load_playtime();
                    if playtime.record(&key, start, end) {
                        let _ = self.store.save_playtime(&playtime);
                    }
                    self.store_session(app, &key);
                    // "Find my saves": for a game with no save folder, see what it changed.
                    if self.guess_after_play(&key, start, end) {
                        let title = self.title_for(&key).unwrap_or_else(|| key.clone());
                        let _ = app.emit("saves-suggested", SavesSuggested { title });
                    }
                }
            }
        }
        let _ = app.emit("library-updated", ());
    }

    /// Back up the running games that are due, without a word: nobody should be told
    /// something every few minutes while playing.
    fn back_up_running(&self, app: &AppHandle, running: &std::collections::HashSet<String>) {
        let settings = self.settings();
        let (Some(every), Some(_)) = (settings.play_backup_minutes, settings.schedule_hours) else { return };
        for key in running {
            let Some(started) = self.sessions.lock().unwrap().started(key) else { continue };
            {
                let mut all = self.play_backups.lock().unwrap();
                let b = all.entry(key.clone()).or_default();
                if !due(started, b.last, every, Utc::now()) || b.again.is_some_and(|t| Instant::now() < t) {
                    continue;
                }
            }
            let result = self.backup_while_playing(key);
            let mut all = self.play_backups.lock().unwrap();
            let b = all.entry(key.clone()).or_default();
            match result {
                Ok(true) => {
                    (b.last, b.again) = (Some(Utc::now()), None);
                    drop(all);
                    let _ = app.emit("library-updated", ());
                }
                // Not now: look again in a minute.
                Ok(false) => b.again = Some(Instant::now() + TRY_AGAIN),
                Err(error) => {
                    (b.last, b.again) = (Some(Utc::now()), None);
                    let first = !std::mem::replace(&mut b.reported, true);
                    drop(all);
                    if first {
                        let title = self.title_for(key).unwrap_or_else(|| key.clone());
                        self.activity(ActivityKind::Error, &format!("{title} couldn't be backed up while playing"), &error, false);
                    }
                }
            }
        }
    }

    /// Back up a running game when its files are at rest. `Ok(false)`: not possible now.
    fn backup_while_playing(&self, key: &str) -> Result<bool, String> {
        // Frozen behind the overlay or console mode, a game can be halfway through saving.
        if crate::pause::any_frozen() || self.cloud_watch.lock().unwrap().contains_key(key) {
            return Ok(false);
        }
        let Some(game) = self.find_scanned(key) else { return Ok(false) };
        let before = exact_state(&self.fresh_saves(&game));
        if before.is_empty() {
            return Ok(false);
        }
        std::thread::sleep(SETTLE);
        let vault = self.vault()?;
        let _w = self.working();
        let saves = self.fresh_saves(&game);
        if exact_state(&saves) != before || crate::pause::any_frozen() {
            return Ok(false);
        }
        match self.reconcile(&vault, &game, &saves) {
            Reconciled::Review => return Ok(false),
            Reconciled::UpToDate => return Ok(true),
            Reconciled::Ready => {}
        }
        let request = BackupRequest {
            game: archive_game(&game),
            saves: &saves,
            label: None,
            kind: BackupKind::Scheduled,
            machine: self.platform.machine_name(),
            store: game.info.store.as_str().into(),
            registry: self.export_registry(&saves.registry_keys),
            slot: None,
            while_playing: true,
        };
        let entry = vault.backup_steady(request, &|| self.fresh_saves(&game), &mut |_, _| {}).map_err(|e| e.to_string())?;
        if entry.is_none() {
            return Ok(false);
        }
        let _ = vault.clear_switch(key);
        self.thin(&vault, key, &game.info.title);
        if let Some(g) = self.scanned.lock().unwrap().iter_mut().find(|g| g.info.key == key) {
            g.saves = saves;
        }
        Ok(true)
    }

    /// A game started: check its save folder now (a launcher syncs before the game
    /// starts) and keep watching it for [`CLOUD_WATCH`] (a game's own cloud syncs after).
    fn start_cloud_watch(&self, app: &AppHandle, key: &str) {
        let has_others = self.vault().ok().and_then(|v| v.slots(key).ok()).is_some_and(|s| s.slots.len() > 1);
        let Some(game) = self.find_scanned(key).filter(|_| has_others) else { return };
        let saves = self.fresh_saves(&game);
        if self.cloud_took_over(app, key, &saves) {
            return;
        }
        let watch = CloudWatch { since: Instant::now(), fingerprint: fingerprint(&saves) };
        self.cloud_watch.lock().unwrap().insert(key.to_string(), watch);
    }

    /// Look again at the save folders of games that started less than [`CLOUD_WATCH`] ago.
    fn watch_clouds(&self, app: &AppHandle) {
        let keys: Vec<String> = {
            let mut watch = self.cloud_watch.lock().unwrap();
            watch.retain(|_, w| w.since.elapsed() < CLOUD_WATCH);
            watch.keys().cloned().collect()
        };
        for key in keys {
            let Some(game) = self.find_scanned(&key) else { continue };
            let saves = self.fresh_saves(&game);
            let now = fingerprint(&saves);
            let changed = self.cloud_watch.lock().unwrap().get_mut(&key).is_some_and(|w| {
                let changed = w.fingerprint != now;
                w.fingerprint = now;
                changed
            });
            if changed && self.cloud_took_over(app, &key, &saves) {
                self.cloud_watch.lock().unwrap().remove(&key);
            }
        }
    }

    /// The save folder holds another save's files: tell the player while they can still
    /// quit, and remember that this game has a cloud of its own.
    fn cloud_took_over(&self, app: &AppHandle, key: &str, saves: &SaveSet) -> bool {
        let Ok(vault) = self.vault() else { return false };
        let Ok(Some(other)) = autosave::claimed_by(&vault, key, saves) else { return false };
        let Ok(state) = vault.slots(key) else { return false };
        let name = |id: &str| state.slots.iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default();
        let _ = vault.mark_cloud_replaced(key);
        let title = self.title_for(key).unwrap_or_else(|| key.to_string());
        let _ = app.emit("cloud-replaced", CloudReplaced { title, played: name(&state.active), other: name(&other) });
        true
    }

    pub fn end_open_sessions(&self) {
        let events = self.sessions.lock().unwrap().end_all();
        if events.is_empty() {
            return;
        }
        let vault = self.vault().ok();
        let mut playtime = self.store.load_playtime();
        for event in events {
            if let SessionEvent::Ended { key, start, end } = event {
                if let Some(v) = &vault {
                    let _ = v.record_session(&key, start, end);
                }
                playtime.record(&key, start, end);
            }
        }
        let _ = self.store.save_playtime(&playtime);
    }

    /// A game was closed: keep what it saved in the save being played.
    fn store_session(&self, app: &AppHandle, key: &str) {
        let title = self.title_for(key).unwrap_or_else(|| key.to_string());
        match self.backup_if_new(app, key, None, BackupKind::Scheduled) {
            Ok(Some(entry)) => {
                let save = self
                    .vault()
                    .ok()
                    .and_then(|v| v.slots(key).ok())
                    .and_then(|s| s.slots.into_iter().find(|x| x.id == entry.slot))
                    .map(|s| s.name)
                    .unwrap_or_default();
                let _ = app.emit("session-saved", SessionSaved { title, save });
            }
            Ok(None) => {}
            Err(error) => {
                let _ = app.emit("session-failed", SessionFailed { title, error });
            }
        }
    }
}
