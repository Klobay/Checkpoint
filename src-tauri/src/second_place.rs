//! Copies backups to the second place in the background (see
//! `checkpoint_core::second_place`): at startup, after every change to the backups and
//! every 10 minutes, so a drive that was plugged in again catches up by itself.
//!
//! It never holds the work lock, so backups, restores and switches don't wait for a slow
//! drive. A backup deleted while it is being copied is skipped; one cut off by quitting
//! is copied again by the next run.

use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use checkpoint_core::library::{ActivityKind, Settings};
use checkpoint_core::second_place::{check, folder_in, sync};
use checkpoint_core::vault::Vault;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Listener, State};

use crate::state::AppState;

const EVERY: Duration = Duration::from_secs(600);
/// Changes come in groups: wait for the rest of them.
const GATHER: Duration = Duration::from_secs(2);
const FILE: &str = "second-place.json";

static WAKE: OnceLock<Sender<()>> = OnceLock::new();
static NOW: Mutex<Progress> = Mutex::new(Progress { available: true, copying: false, waiting: 0, error: None });

struct Progress {
    available: bool,
    copying: bool,
    waiting: usize,
    error: Option<String>,
}

/// Remembered between starts, to say how old the copy on a drive that isn't there is.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Remembered {
    dir: PathBuf,
    last_copied: Option<DateTime<Utc>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    dir: PathBuf,
    available: bool,
    copying: bool,
    waiting: usize,
    last_copied: Option<DateTime<Utc>>,
    error: Option<String>,
    /// Both folders are on one drive.
    same_drive: bool,
}

pub fn wake() {
    if let Some(tx) = WAKE.get() {
        let _ = tx.send(());
    }
}

/// `C:` or `\\server\share`; `None` where paths don't say.
fn drive(path: &Path) -> Option<String> {
    match path.components().next() {
        Some(Component::Prefix(p)) => Some(p.as_os_str().to_string_lossy().to_lowercase()),
        _ => None,
    }
}

fn remembered(st: &AppState, dir: &Path) -> Option<DateTime<Utc>> {
    let text = std::fs::read(st.store.dir.join(FILE)).ok()?;
    let r: Remembered = serde_json::from_slice(&text).ok()?;
    (r.dir == dir).then_some(r.last_copied).flatten()
}

fn report(app: &AppHandle, f: impl FnOnce(&mut Progress)) {
    f(&mut NOW.lock().unwrap());
    let _ = app.emit("second-place-updated", ());
}

pub fn start(app: AppHandle, state: Arc<AppState>) {
    let (tx, rx) = channel();
    let _ = WAKE.set(tx);
    app.listen("library-updated", |_| wake());
    std::thread::spawn(move || {
        // One note in Activity per problem, until copying works again.
        let mut noted = false;
        loop {
            run(&app, &state, &mut noted);
            if let Err(RecvTimeoutError::Disconnected) = rx.recv_timeout(EVERY) {
                return;
            }
            std::thread::sleep(GATHER);
            while rx.try_recv().is_ok() {}
        }
    });
}

fn run(app: &AppHandle, state: &AppState, noted: &mut bool) {
    let settings = state.settings();
    let Some(dir) = settings.second_dir else { return };
    let Ok(first) = state.vault() else { return };
    let mut shown = Instant::now();
    let result = sync(&first, &dir, settings.retention, &mut |done, total| {
        if done == 0 || shown.elapsed() > Duration::from_millis(500) {
            shown = Instant::now();
            report(app, |p| (p.available, p.copying, p.waiting) = (true, true, total - done));
        }
        state.settings().second_dir.as_ref() == Some(&dir)
    });
    if state.settings().second_dir.as_ref() != Some(&dir) {
        return report(app, |p| p.copying = false);
    }
    let available = Vault::open(&dir).is_ok();
    let error = match &result {
        Ok(r) if r.failed > 0 => Some(format!(
            "{} in your backups folder {} damaged and couldn't be copied.",
            if r.failed == 1 { "1 backup".to_string() } else { format!("{} backups", r.failed) },
            if r.failed == 1 { "is" } else { "are" }
        )),
        Err(e) if available => Some(e.to_string()),
        _ => None,
    };
    if result.is_ok() {
        let r = Remembered { dir: dir.clone(), last_copied: Some(Utc::now()) };
        let _ = state.store.write_text(FILE, &serde_json::to_string(&r).unwrap_or_default());
    }
    if let (Some(e), false) = (&error, *noted) {
        state.activity(ActivityKind::Error, "Copying to the second place didn't work", e, false);
    }
    // A drive that isn't there says nothing about whether the problem is over.
    if available {
        *noted = error.is_some();
    }
    report(app, |p| {
        (p.available, p.copying, p.error) = (available, false, error);
        if result.is_ok() {
            p.waiting = 0;
        }
    });
}

#[tauri::command]
pub async fn second_place_status(state: State<'_, Arc<AppState>>) -> Result<Option<Status>, String> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(dir) = st.settings().second_dir else { return Ok(None) };
        let first = drive(&st.vault_dir());
        let last_copied = remembered(&st, &dir);
        let p = NOW.lock().unwrap();
        Ok(Some(Status {
            available: p.available,
            copying: p.copying,
            waiting: p.waiting,
            error: p.error.clone(),
            last_copied,
            same_drive: first.is_some() && first == drive(&dir),
            dir,
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Use the folder the user picked, or stop using the second place (`None`). Nothing in
/// it is deleted.
#[tauri::command]
pub async fn set_second_place(app: AppHandle, state: State<'_, Arc<AppState>>, picked: Option<PathBuf>) -> Result<Settings, String> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let dir = match picked {
            Some(p) => {
                let dir = folder_in(&p);
                check(&st.vault_dir(), &dir).map_err(|e| e.to_string())?;
                Vault::open(&dir).map_err(|e| e.to_string())?;
                Some(dir)
            }
            None => None,
        };
        let mut current = st.settings.lock().unwrap();
        let next = Settings { second_dir: dir, ..current.clone() };
        st.store.save_settings(&next).map_err(|e| e.to_string())?;
        *current = next.clone();
        drop(current);
        report(&app, |p| *p = Progress { available: true, copying: false, waiting: 0, error: None });
        wake();
        Ok(next)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn copy_to_second_place() {
    wake();
}
