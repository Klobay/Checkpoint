//! What the setup window does, apart from drawing itself: it carries Checkpoint's NSIS
//! installer and runs it silently, so people see Checkpoint's design instead of the wizard.
//! In-app updates start this file with `/P /UPDATE /R`; then it updates and closes by itself.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::AppHandle;

/// The NSIS installer, embedded by build.rs from `CHECKPOINT_PAYLOAD` (empty in dev builds).
static PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.exe"));
const VERSION: &str = env!("CHECKPOINT_APP_VERSION");
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Checkpoint";

/// Started by an installed copy of Checkpoint to update itself.
pub fn is_update<S: AsRef<str>>(args: &[S]) -> bool {
    args.iter().any(|a| a.as_ref().eq_ignore_ascii_case("/UPDATE"))
}

/// The arguments for the NSIS installer, as one raw command line: NSIS wants `/D=` last and
/// without quotes, even when the folder has spaces.
pub fn command_line(dir: Option<&str>, update: bool) -> String {
    if update {
        // NSIS restarts Checkpoint when it is done (/R).
        return "/S /UPDATE /R".into();
    }
    match dir.map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => format!("/S /D={d}"),
        None => "/S".into(),
    }
}

/// What an NSIS exit code means for the person installing.
pub fn exit_message(code: i32) -> String {
    match code {
        1 => "Setup was cancelled or failed. Try again.".into(),
        2 => "A newer version of Checkpoint may already be installed, or Checkpoint couldn't be closed. Close Checkpoint and try again.".into(),
        c => format!("Setup failed (code {c}). Try again, or download the setup again from the releases page."),
    }
}

fn args() -> Vec<String> {
    std::env::args().skip(1).collect()
}

/// A value from Checkpoint's uninstall entry, without the quotes NSIS writes around paths.
#[cfg(windows)]
fn uninstall_value(name: &str) -> Option<String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(UNINSTALL_KEY).ok()?;
    let v: String = key.get_value(name).ok()?;
    Some(v.trim().trim_matches('"').to_string()).filter(|v| !v.is_empty())
}

#[cfg(not(windows))]
fn uninstall_value(_name: &str) -> Option<String> {
    let _ = UNINSTALL_KEY;
    None
}

/// Where Checkpoint goes: where it was installed before, else `%LOCALAPPDATA%\Checkpoint`
/// (the same default as the NSIS installer).
fn default_dir() -> String {
    uninstall_value("InstallLocation")
        .or_else(|| dirs::data_local_dir().map(|d| d.join("Checkpoint").display().to_string()))
        .unwrap_or_default()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupInfo {
    version: &'static str,
    update: bool,
    default_dir: String,
    /// False in a dev build made without the app inside.
    has_payload: bool,
}

#[tauri::command]
pub fn setup_info() -> SetupInfo {
    SetupInfo { version: VERSION, update: is_update(&args()), default_dir: default_dir(), has_payload: !PAYLOAD.is_empty() }
}

#[tauri::command]
pub async fn pick_folder(app: AppHandle, current: String) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app.dialog().file().set_title("Install Checkpoint to");
    // Start in the folder that holds the current choice, which may not exist yet.
    if let Some(parent) = Path::new(&current).parent().filter(|p| p.is_dir()) {
        dialog = dialog.set_directory(parent);
    }
    let picked = dialog.blocking_pick_folder()?.into_path().ok()?;
    // Installing straight into a drive or a shared folder would mix files: use a subfolder.
    let dir = if picked.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Checkpoint")) { picked } else { picked.join("Checkpoint") };
    Some(dir.display().to_string())
}

fn run_payload(line: &str) -> Result<(), String> {
    if PAYLOAD.is_empty() {
        return Err("This setup was built without Checkpoint inside. Download the setup from the releases page.".into());
    }
    let path = std::env::temp_dir().join(format!("checkpoint-install-{}.exe", std::process::id()));
    std::fs::write(&path, PAYLOAD).map_err(|e| format!("Setup couldn't unpack Checkpoint. Free some space and try again. Details: {e}"))?;
    let mut cmd = std::process::Command::new(&path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.raw_arg(line);
    }
    #[cfg(not(windows))]
    cmd.args(line.split(' '));
    let status = cmd.status();
    let _ = std::fs::remove_file(&path);
    let status = status.map_err(|e| format!("Setup couldn't start the installer. Details: {e}"))?;
    match status.code() {
        Some(0) => Ok(()),
        Some(c) => Err(exit_message(c)),
        None => Err(exit_message(-1)),
    }
}

/// Windows keeps the old icon of a program pinned to the taskbar or Start, even after the
/// program changes. Ask it to look again, so a new logo shows. Failing changes nothing.
fn refresh_icons() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("ie4uinit.exe").arg("-show").creation_flags(CREATE_NO_WINDOW).status();
    }
}

/// Install (or update) Checkpoint. In update mode the window closes when it is done, and
/// the installer starts Checkpoint again.
#[tauri::command]
pub async fn install(app: AppHandle, dir: Option<String>) -> Result<(), String> {
    let update = is_update(&args());
    let line = command_line(dir.as_deref(), update);
    tauri::async_runtime::spawn_blocking(move || run_payload(&line)).await.map_err(|e| e.to_string())??;
    let _ = tauri::async_runtime::spawn_blocking(refresh_icons).await;
    if update {
        app.exit(0);
    }
    Ok(())
}

fn installed_exe(dir: Option<&str>) -> Option<PathBuf> {
    uninstall_value("DisplayIcon")
        .map(PathBuf::from)
        .or_else(|| dir.map(|d| Path::new(d).join("Checkpoint.exe")))
        .filter(|p| p.is_file())
}

/// Leave setup: keep or remove the desktop shortcut NSIS made, and open Checkpoint if asked.
#[tauri::command]
pub fn finish(app: AppHandle, desktop_shortcut: bool, open: bool, dir: Option<String>) -> Result<(), String> {
    if !desktop_shortcut {
        if let Some(desktop) = dirs::desktop_dir() {
            let _ = std::fs::remove_file(desktop.join("Checkpoint.lnk"));
        }
    }
    if open {
        let exe = installed_exe(dir.as_deref()).ok_or("Checkpoint is installed, but Setup couldn't find it to open it. Open it from the Start menu.")?;
        std::process::Command::new(exe).spawn().map_err(|e| format!("Couldn't open Checkpoint. Open it from the Start menu. Details: {e}"))?;
    }
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_flag_means_update_mode() {
        assert!(is_update(&["/P", "/UPDATE", "/R"]));
        assert!(is_update(&["/update"]));
        assert!(!is_update::<&str>(&[]));
        assert!(!is_update(&["/S"]));
    }

    #[test]
    fn fresh_install_puts_the_folder_last_and_unquoted() {
        assert_eq!(command_line(Some(r"D:\My Games\Checkpoint"), false), r"/S /D=D:\My Games\Checkpoint");
        assert_eq!(command_line(None, false), "/S");
        assert_eq!(command_line(Some("  "), false), "/S");
    }

    #[test]
    fn update_restarts_the_app_and_ignores_the_folder() {
        assert_eq!(command_line(Some(r"C:\X"), true), "/S /UPDATE /R");
    }

    #[test]
    fn exit_codes_have_plain_messages() {
        assert!(exit_message(2).contains("newer version"));
        assert!(exit_message(1).contains("cancelled or failed"));
        assert!(exit_message(77).contains("77"));
    }
}
