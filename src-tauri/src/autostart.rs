//! "Start with Windows": the Run key starts Checkpoint in the tray. Windows is the only
//! place this is stored, so the switch always shows what will really happen.

use std::path::Path;
use std::sync::Arc;

use tauri::State;

use crate::state::AppState;

pub fn command_for(exe: &Path) -> String {
    format!("\"{}\" --tray", exe.display())
}

/// `value` (what the Run key holds) starts this copy of Checkpoint.
pub fn matches(value: Option<&str>, exe: &Path) -> bool {
    value.is_some_and(|v| v.trim().to_lowercase() == command_for(exe).to_lowercase())
}

/// Task Manager's "Disabled" for a startup app: an odd first byte in `StartupApproved`.
pub fn turned_off_in_windows(approved: Option<&[u8]>) -> bool {
    approved.and_then(|b| b.first()).is_some_and(|b| b & 1 == 1)
}

#[cfg(windows)]
mod registry {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    /// The uninstaller removes a value with the product's name.
    const NAME: &str = "Checkpoint";

    pub fn read() -> (Option<String>, Option<Vec<u8>>) {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let value = user.open_subkey(RUN).and_then(|k| k.get_value(NAME)).ok();
        let approved = user.open_subkey(APPROVED).and_then(|k| k.get_raw_value(NAME)).ok().map(|v| v.bytes.to_vec());
        (value, approved)
    }

    pub fn write(command: Option<&str>) -> std::io::Result<()> {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let (run, _) = user.create_subkey(RUN)?;
        if let Ok(k) = user.open_subkey_with_flags(APPROVED, KEY_SET_VALUE) {
            let _ = k.delete_value(NAME);
        }
        match command {
            Some(c) => run.set_value(NAME, &c.to_string()),
            None => match run.delete_value(NAME) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
        }
    }
}

#[cfg(not(windows))]
mod registry {
    pub fn read() -> (Option<String>, Option<Vec<u8>>) {
        (None, None)
    }
    pub fn write(_command: Option<&str>) -> std::io::Result<()> {
        Err(std::io::Error::other("only on Windows"))
    }
}

fn is_on() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let (value, approved) = registry::read();
    matches(value.as_deref(), &exe) && !turned_off_in_windows(approved.as_deref())
}

#[tauri::command]
pub fn get_autostart() -> bool {
    is_on()
}

/// Turning it on also keeps Checkpoint in the tray: closing the window would otherwise
/// end what Windows started.
#[tauri::command]
pub fn set_autostart(state: State<'_, Arc<AppState>>, on: bool) -> Result<bool, String> {
    let failed = |e: String| format!("Windows didn't let Checkpoint change its startup apps. Details: {e}");
    let exe = std::env::current_exe().map_err(|e| failed(e.to_string()))?;
    registry::write(on.then(|| command_for(&exe)).as_deref()).map_err(|e| failed(e.to_string()))?;
    if on {
        let mut settings = state.settings.lock().unwrap();
        if !settings.tray {
            settings.tray = true;
            state.store.save_settings(&settings).map_err(|e| e.to_string())?;
        }
    }
    Ok(is_on())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_quotes_the_program_and_starts_in_the_tray() {
        assert_eq!(command_for(Path::new(r"C:\My Apps\Checkpoint.exe")), r#""C:\My Apps\Checkpoint.exe" --tray"#);
    }

    #[test]
    fn matches_this_copy_only() {
        let exe = Path::new(r"C:\My Apps\Checkpoint.exe");
        assert!(matches(Some(r#""c:\my apps\checkpoint.EXE" --tray"#), exe));
        assert!(!matches(None, exe));
        // Moved after it was turned on: the switch reads as off.
        assert!(!matches(Some(r#""D:\Old\Checkpoint.exe" --tray"#), exe));
    }

    #[test]
    fn task_managers_disabled_reads_as_off() {
        assert!(turned_off_in_windows(Some(&[3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8])));
        assert!(!turned_off_in_windows(Some(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])));
        assert!(!turned_off_in_windows(None));
    }
}
