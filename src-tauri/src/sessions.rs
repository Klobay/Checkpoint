//! Play sessions, however the game was started: a game is played while a program from
//! its install folder runs. When a session ends, the progress is stored in the save
//! being played ("Playing now").
//!
//! Running programs are checked every 5 seconds while a game is being played or Play
//! was just pressed, otherwise every minute.

use std::sync::Arc;
use std::time::{Duration, Instant};

use checkpoint_core::library::Store;
use checkpoint_core::sessions::{running_games, SessionEvent};
use checkpoint_core::vault::BackupKind;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::state::AppState;

const FAST_POLL: Duration = Duration::from_secs(5);
const IDLE_POLL: Duration = Duration::from_secs(60);
/// How long Play waits for the game to show up before going back to normal.
pub const PLAY_WAIT: Duration = Duration::from_secs(180);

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
                }
                SessionEvent::Ended { key, start, end } => {
                    if let Some(v) = &vault {
                        let _ = v.record_session(&key, start, end);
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
