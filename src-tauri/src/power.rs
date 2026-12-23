//! What a console's own menu does to the machine: sleep, restart, shut down, quit. And how
//! full the controller's battery is.

use std::sync::Arc;

use serde::Deserialize;
use tauri::{AppHandle, State};

use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PowerAction {
    Sleep,
    Restart,
    ShutDown,
    /// End Checkpoint, also when it is set to keep running in the tray.
    Quit,
}

/// What `shutdown.exe` gets for the actions that end Windows.
fn shutdown_args(action: PowerAction) -> Option<[&'static str; 3]> {
    match action {
        PowerAction::Restart => Some(["/r", "/t", "0"]),
        PowerAction::ShutDown => Some(["/s", "/t", "0"]),
        PowerAction::Sleep | PowerAction::Quit => None,
    }
}

/// Backups, restores and switches going on are finished before anything ends.
#[tauri::command]
pub async fn power(app: AppHandle, state: State<'_, Arc<AppState>>, action: PowerAction) -> Result<(), String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        if action == PowerAction::Quit {
            crate::quit::quit(&app);
            return Ok(());
        }
        let work = crate::quit::when_idle(&state.work, crate::quit::PATIENCE);
        let Some(args) = shutdown_args(action) else { return platform::sleep() };
        platform::end_windows(args)?;
        // Before Windows closes it: sessions end properly, and a paused game can close too.
        drop(work);
        crate::quit::quit(&app);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// How full the first wireless controller's battery is, from 0 (empty) to 3 (full).
/// `None` for wired controllers, ones Windows doesn't report, and no controller at all.
#[tauri::command]
pub fn controller_battery() -> Option<u8> {
    platform::batteries().into_iter().find_map(|(kind, level)| battery_level(kind, level))
}

/// From XInput's battery type and level.
fn battery_level(kind: u8, level: u8) -> Option<u8> {
    const ALKALINE: u8 = 2;
    const NIMH: u8 = 3;
    (matches!(kind, ALKALINE | NIMH) && level <= 3).then_some(level)
}

#[cfg(windows)]
mod platform {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const HWND_BROADCAST: isize = 0xFFFF;
    const WM_SYSCOMMAND: u32 = 0x0112;
    const SC_MONITORPOWER: usize = 0xF170;
    const MONITOR_OFF: isize = 2;
    const GAMEPAD: u8 = 0;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Battery {
        kind: u8,
        level: u8,
    }

    #[link(name = "powrprof")]
    extern "system" {
        fn SetSuspendState(hibernate: u8, force: u8, wakeup_events_disabled: u8) -> u8;
    }
    #[link(name = "user32")]
    extern "system" {
        fn PostMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> i32;
    }
    #[link(name = "xinput1_4", kind = "raw-dylib")]
    extern "system" {
        fn XInputGetBatteryInformation(index: u32, device: u8, out: *mut Battery) -> u32;
    }

    /// Returns once the PC is awake again.
    pub fn sleep() -> Result<(), String> {
        unsafe {
            // PCs with Modern Standby refuse this; for them, turning the screen off is sleep.
            if SetSuspendState(0, 0, 0) == 0 && PostMessageW(HWND_BROADCAST, WM_SYSCOMMAND, SC_MONITORPOWER, MONITOR_OFF) == 0 {
                return Err("Windows didn't let the PC go to sleep.".into());
            }
        }
        Ok(())
    }

    pub fn end_windows(args: [&str; 3]) -> Result<(), String> {
        let done = std::process::Command::new("shutdown").args(args).creation_flags(CREATE_NO_WINDOW).status();
        match done {
            Ok(s) if s.success() => Ok(()),
            _ => Err("Windows didn't let Checkpoint do that. Use the Start menu instead.".into()),
        }
    }

    pub fn batteries() -> Vec<(u8, u8)> {
        (0..4)
            .filter_map(|i| {
                let mut b = Battery::default();
                (unsafe { XInputGetBatteryInformation(i, GAMEPAD, &mut b) } == 0).then_some((b.kind, b.level))
            })
            .collect()
    }
}

#[cfg(not(windows))]
mod platform {
    const ONLY_WINDOWS: &str = "This only works on Windows.";

    pub fn sleep() -> Result<(), String> {
        Err(ONLY_WINDOWS.into())
    }
    pub fn end_windows(_args: [&str; 3]) -> Result<(), String> {
        Err(ONLY_WINDOWS.into())
    }
    pub fn batteries() -> Vec<(u8, u8)> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_the_ones_the_app_sends() {
        let read = |s: &str| serde_json::from_str::<PowerAction>(&format!("\"{s}\"")).unwrap();
        assert_eq!(read("sleep"), PowerAction::Sleep);
        assert_eq!(read("restart"), PowerAction::Restart);
        assert_eq!(read("shutDown"), PowerAction::ShutDown);
        assert_eq!(read("quit"), PowerAction::Quit);
    }

    #[test]
    fn only_restart_and_shut_down_end_windows() {
        assert_eq!(shutdown_args(PowerAction::Restart), Some(["/r", "/t", "0"]));
        assert_eq!(shutdown_args(PowerAction::ShutDown), Some(["/s", "/t", "0"]));
        assert_eq!(shutdown_args(PowerAction::Sleep), None);
        assert_eq!(shutdown_args(PowerAction::Quit), None);
    }

    #[test]
    fn a_battery_level_is_known_only_for_wireless_controllers() {
        assert_eq!(battery_level(0, 0), None); // disconnected
        assert_eq!(battery_level(1, 3), None); // wired
        assert_eq!(battery_level(2, 0), Some(0));
        assert_eq!(battery_level(3, 3), Some(3));
        assert_eq!(battery_level(0xFF, 2), None); // unknown
        assert_eq!(battery_level(3, 9), None);
    }
}
