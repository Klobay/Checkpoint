//! App updates from this repository's GitHub releases. The signing key's public half is
//! built in by `npm run release` (`CHECKPOINT_UPDATER_PUBKEY`); a build without it
//! (e.g. `npm run tauri dev`) says updates aren't set up instead of failing.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::state::AppState;

const PUBKEY: Option<&str> = option_env!("CHECKPOINT_UPDATER_PUBKEY");
const NOT_SET_UP: &str =
    "This copy of Checkpoint can't update itself. Install it from the releases page once, and later updates arrive here automatically.";

/// Where a portable copy downloads its new version.
pub const RELEASES_PAGE: &str = "https://github.com/Klobay/Checkpoint/releases/latest";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
    pub date: Option<String>,
    /// This copy runs without being installed: the update is downloaded by hand.
    pub portable: bool,
}

/// An installed copy sits next to the NSIS uninstaller or under Program Files (MSI).
/// Anything else is the portable .exe, which the updater's installer would not replace.
pub fn is_installed_at(exe: &Path, program_dirs: &[PathBuf]) -> bool {
    let dir = exe.parent().unwrap_or(exe);
    dir.join("uninstall.exe").is_file() || program_dirs.iter().any(|p| !p.as_os_str().is_empty() && exe.starts_with(p))
}

fn portable() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let dirs: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
        .iter()
        .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
        .collect();
    !is_installed_at(&exe, &dirs)
}

#[derive(Default)]
pub struct Pending(pub Mutex<Option<Update>>);

fn info(u: &Update) -> UpdateInfo {
    UpdateInfo { version: u.version.clone(), notes: u.body.clone(), date: u.date.map(|d| d.to_string()), portable: portable() }
}

/// Ask the releases repository for a newer version. Remembers it for `install_update`
/// and tells the window (`update-available`).
pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let Some(key) = PUBKEY.filter(|k| !k.trim().is_empty()) else { return Err(NOT_SET_UP.into()) };
    let updater = app.updater_builder().pubkey(key).build().map_err(|e| e.to_string())?;
    let found = updater.check().await.map_err(|e| {
        format!("Couldn't check for updates. Check your internet connection and try again. Details: {e}")
    })?;
    let out = found.as_ref().map(info);
    *app.state::<Pending>().0.lock().unwrap() = found;
    if let Some(i) = &out {
        let _ = app.emit("update-available", i.clone());
    }
    Ok(out)
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    check(&app).await
}

/// The update found earlier this session, if any.
#[tauri::command]
pub fn pending_update(pending: State<'_, Pending>) -> Option<UpdateInfo> {
    pending.0.lock().unwrap().as_ref().map(info)
}

#[derive(Serialize, Clone)]
struct UpdateProgress {
    done: u64,
    total: Option<u64>,
}

/// Download and install the pending update, then restart into it.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    if portable() {
        return Err("This copy of Checkpoint is portable, so it can't update itself. Download the new version from the releases page.".into());
    }
    let update = app.state::<Pending>().0.lock().unwrap().take();
    let update = match update {
        Some(u) => u,
        None => {
            check(&app).await?;
            app.state::<Pending>().0.lock().unwrap().take().ok_or("Checkpoint is already up to date.")?
        }
    };
    let mut done = 0u64;
    let a = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                done += chunk as u64;
                let _ = a.emit("update-progress", UpdateProgress { done, total });
            },
            || {},
        )
        .await
        .map_err(|e| format!("The update couldn't be installed. Try again, or download it from the releases page. Details: {e}"))?;
    app.restart();
}

/// Open the latest release in the browser, for portable copies.
#[tauri::command]
pub fn open_releases_page(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(RELEASES_PAGE, None::<&str>).map_err(|e| e.to_string())
}

/// Check at startup and once a day while the app runs, when the setting is on.
pub fn start(app: AppHandle, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        loop {
            if state.settings().auto_update_check {
                let _ = check(&app).await;
            }
            tokio::time::sleep(std::time::Duration::from_secs(24 * 3600)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nsis_install_is_not_portable() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("uninstall.exe"), b"").unwrap();
        assert!(is_installed_at(&dir.path().join("checkpoint.exe"), &[]));
    }

    #[test]
    fn program_files_install_is_not_portable() {
        let pf = PathBuf::from(r"C:\Program Files");
        assert!(is_installed_at(&pf.join("Checkpoint").join("checkpoint.exe"), &[pf]));
    }

    #[test]
    fn loose_exe_is_portable() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("Checkpoint_0.2.0_x64_portable.exe");
        assert!(!is_installed_at(&exe, &[PathBuf::from(r"C:\Program Files"), PathBuf::new()]));
    }
}
