//! Play: start a game with the save being played in its folder. The progress already
//! in the folder is stored first; the session watcher (`sessions.rs`) stores what the
//! game saves once it closes.

use std::path::PathBuf;
use std::sync::Arc;

use checkpoint_core::launch::{launch_target, program_candidates, Launch};
use checkpoint_core::switch::is_inside;
use checkpoint_core::vault::BackupKind;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

use crate::autocheck::{review_message, Reconciled};
use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;
type R<T> = Result<T, String>;

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PlayResult {
    /// The game (or its launcher) was started.
    Launched,
    /// Several programs could be the game: the user picks one, then Play again.
    Pick { candidates: Vec<PathBuf> },
    /// The save folder holds files Checkpoint can't place: the user answers first.
    Review { message: String },
}

impl AppState {
    fn play(&self, app: &AppHandle, key: &str, program: Option<PathBuf>) -> R<PlayResult> {
        let game = self.find_scanned(key).ok_or_else(|| "This game is no longer in the library. Scan again.".to_string())?;
        let title = game.info.title.clone();
        if self.sessions.lock().unwrap().is_open(key) {
            return Err(format!("{title} is already running."));
        }
        if let Some(p) = program {
            self.remember_program(key, &game.info.install_dir, p)?;
        }
        let chosen = self.store.load_programs().remove(key);
        let store_id = match game.info.store {
            checkpoint_core::library::Store::Steam => game.info.store_id.clone().or_else(|| game.steam_id.map(|i| i.to_string())),
            _ => game.info.store_id.clone(),
        };
        let target = launch_target(game.info.store, store_id.as_deref(), &game.info.install_dir, chosen.as_deref());
        match &target {
            Launch::None => {
                return Err(format!(
                    "Checkpoint can't find {title}'s program in its folder. Start it from its launcher; Checkpoint still \
                     notices while it runs and stores the progress when it closes."
                ))
            }
            Launch::Pick(candidates) => return Ok(PlayResult::Pick { candidates: candidates.clone() }),
            _ => {}
        }
        // Make sure the folder holds the save being played, and keep any progress in it.
        if self.reconcile_key(key) == Some(Reconciled::Review) {
            return Ok(PlayResult::Review { message: review_message(&title) });
        }
        self.backup_if_new(app, key, None, BackupKind::Scheduled)
            .map_err(|e| format!("{title} wasn't started: Checkpoint couldn't keep the progress in its save folder first. {e}"))?;
        match target {
            Launch::Url(url) => app.opener().open_url(url, None::<&str>).map_err(|e| format!("Couldn't start {title}. {e}"))?,
            Launch::Program(exe) => {
                let mut cmd = std::process::Command::new(&exe);
                if let Some(dir) = exe.parent() {
                    cmd.current_dir(dir);
                }
                cmd.spawn().map_err(|e| format!("Couldn't start {title} ({}). {e}", exe.display()))?;
            }
            Launch::Pick(_) | Launch::None => unreachable!("handled above"),
        }
        *self.play_pending.lock().unwrap() = Some((key.to_string(), std::time::Instant::now()));
        Ok(PlayResult::Launched)
    }

    fn remember_program(&self, key: &str, install_dir: &std::path::Path, program: PathBuf) -> R<()> {
        if !program.is_file() || !is_inside(&program, install_dir) {
            return Err("Pick a program inside the game's folder.".into());
        }
        let mut programs = self.store.load_programs();
        programs.insert(key.to_string(), program);
        self.store.save_programs(&programs).map_err(|e| e.to_string())
    }
}

#[tauri::command]
pub async fn play_game(app: AppHandle, state: S<'_>, game_key: String, program: Option<PathBuf>) -> R<PlayResult> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || st.play(&a, &game_key, program)).await.map_err(|e| e.to_string())?;
    let _ = app.emit("library-updated", ());
    r
}

/// Stop a running game: end its programs, like Task Manager. The session ends at the
/// next look at running programs, and the progress is stored as after any session.
#[tauri::command]
pub async fn stop_game(state: S<'_>, game_key: String) -> R<usize> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let game = st.find_scanned(&game_key).ok_or_else(|| "This game is no longer in the library. Scan again.".to_string())?;
        let stopped = checkpoint_core::sessions::stop_game(st.platform.as_ref(), &game.info.install_dir);
        if stopped == 0 && st.sessions.lock().unwrap().is_open(&game_key) {
            return Err(format!("Windows didn't let Checkpoint stop {}. Close it from the game or Task Manager.", game.info.title));
        }
        Ok(stopped)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Programs in the game's folder that could be the game.
#[tauri::command]
pub async fn program_candidates_of(state: S<'_>, game_key: String) -> R<Vec<PathBuf>> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let game = st.find_scanned(&game_key).ok_or_else(|| "This game is no longer in the library. Scan again.".to_string())?;
        Ok(program_candidates(&game.info.install_dir))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The program Play starts for this game, and the one in use now (if picked).
#[tauri::command]
pub async fn chosen_program(state: S<'_>, game_key: String) -> R<Option<PathBuf>> {
    Ok(state.store.load_programs().remove(&game_key))
}

#[tauri::command]
pub async fn set_program(state: S<'_>, game_key: String, program: PathBuf) -> R<()> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let game = st.find_scanned(&game_key).ok_or_else(|| "This game is no longer in the library. Scan again.".to_string())?;
        st.remember_program(&game_key, &game.info.install_dir, program)
    })
    .await
    .map_err(|e| e.to_string())?
}
