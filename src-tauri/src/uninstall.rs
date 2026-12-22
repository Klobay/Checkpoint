//! The uninstall window: `Checkpoint.exe --uninstall`, also what Windows' "Installed apps"
//! page starts.
//!
//! A running program can't be deleted, so Checkpoint copies itself to the temp folder and
//! shows the window from there. The files are removed by the installer's own
//! `uninstall.exe`, run silently. Backups are never deleted.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use checkpoint_core::library::AppStore;
use checkpoint_core::uninstall::removable;
use serde::Serialize;
use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};

const FLAG: &str = "--uninstall";
const UNINSTALLER: &str = "uninstall.exe";
const APP: &str = "Checkpoint.exe";
/// The app's own folder name; the uninstall window runs under another one.
const IDENTIFIER: &str = "app.checkpoint.desktop";
/// A little longer than Checkpoint itself waits for a backup to finish.
const PATIENCE: Duration = Duration::from_secs(130);

/// What `--uninstall` means for these arguments.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// An installer or a tool wants the plain uninstaller: pass these on to it.
    HandOver(Vec<String>),
    /// Show the window from a copy.
    Copy,
    /// This is the copy; Checkpoint is installed in this folder.
    Window(PathBuf),
}

fn step(args: &[String]) -> Option<Step> {
    let at = args.iter().skip(1).position(|a| a == FLAG)? + 2;
    let rest = &args[at..];
    let plain = |a: &String| {
        let a = a.to_ascii_uppercase();
        a == "/P" || a == "/S" || a == "/UPDATE" || a.starts_with("_?=")
    };
    Some(if rest.iter().any(plain) {
        Step::HandOver(rest.to_vec())
    } else if let Some(dir) = rest.first() {
        Step::Window(PathBuf::from(dir))
    } else {
        Step::Copy
    })
}

/// Handle `--uninstall`. `false`: this is a normal start.
pub fn handled(args: &[String], context: impl FnOnce() -> tauri::Context) -> bool {
    let Some(step) = step(args) else { return false };
    let here = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
    match step {
        Step::HandOver(rest) => {
            let code = run_uninstaller(&here, &rest.join(" ")).ok().flatten().unwrap_or(1);
            std::process::exit(code);
        }
        Step::Copy => {
            if open_copy(&here).is_err() {
                // Without room for a copy, the plain uninstaller still works.
                let _ = Command::new(here.join(UNINSTALLER)).spawn();
            }
        }
        Step::Window(dir) => window(dir, context()),
    }
    true
}

fn temp_dir() -> PathBuf {
    std::env::temp_dir().join("Checkpoint-uninstall")
}

fn open_copy(installed: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(temp_dir())?;
    let copy = temp_dir().join("Checkpoint Uninstall.exe");
    // When its window is already open the file is in use, and that window is enough.
    if std::fs::copy(installed.join(APP), &copy).is_err() && copy.is_file() {
        return Ok(());
    }
    Command::new(copy).arg(FLAG).arg(installed).current_dir(temp_dir()).spawn().map(|_| ())
}

/// Run the plain uninstaller with `line`, wait, and return its exit code.
fn run_uninstaller(dir: &Path, line: &str) -> std::io::Result<Option<i32>> {
    let mut cmd = Command::new(dir.join(UNINSTALLER));
    // NSIS wants `_?=` last and without quotes, even with spaces in the path.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.raw_arg(line);
    }
    #[cfg(not(windows))]
    cmd.args(line.split(' '));
    Ok(cmd.status()?.code())
}

struct Installed(PathBuf);

fn window(dir: PathBuf, mut context: tauri::Context) {
    let config = context.config_mut();
    config.app.windows.clear();
    config.identifier = "app.checkpoint.uninstall".into();
    tauri::Builder::default()
        .manage(Installed(dir))
        .setup(|app| {
            WebviewWindowBuilder::new(app, "uninstall", WebviewUrl::default())
                .title("Uninstall Checkpoint")
                .inner_size(520.0, 360.0)
                .resizable(false)
                .maximizable(false)
                .decorations(false)
                .center()
                .background_color(tauri::window::Color(9, 9, 9, 255))
                .data_directory(temp_dir().join("WebView"))
                .initialization_script("window.__CHECKPOINT_UNINSTALL__ = true;")
                .build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![uninstall_info, uninstall, open_backups])
        .run(context)
        .expect("The uninstall window couldn't start");
}

/// Checkpoint's folders in Roaming (settings) and Local (the window's own data).
fn data_dirs(app: &tauri::AppHandle) -> Vec<PathBuf> {
    [app.path().data_dir(), app.path().local_data_dir()].into_iter().flatten().map(|d| d.join(IDENTIFIER)).collect()
}

/// Every folder with backups in it: the backups folder, the second place and where
/// backup files were saved to.
fn backup_folders(app: &tauri::AppHandle) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let Some(data) = data_dirs(app).into_iter().next() else { return (vec![], vec![]) };
    let settings = AppStore::new(data.clone()).load_settings();
    let main = crate::state::vault_dir_in(checkpoint_core::platform::current().as_ref(), &data, &settings);
    let shown: Vec<PathBuf> = std::iter::once(main).chain(settings.second_dir).collect();
    let keep = shown.iter().cloned().chain(settings.backup_dir).collect();
    (shown, keep)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UninstallInfo {
    /// Folders with backups that exist now.
    backups: Vec<PathBuf>,
}

#[tauri::command]
fn uninstall_info(app: tauri::AppHandle) -> UninstallInfo {
    UninstallInfo { backups: backup_folders(&app).0.into_iter().filter(|d| d.is_dir()).collect() }
}

#[tauri::command]
fn open_backups(app: tauri::AppHandle) {
    if let Some(dir) = uninstall_info(app).backups.first() {
        let _ = Command::new("explorer").arg(dir).spawn();
    }
}

/// Windows doesn't let anyone write to a program that runs.
fn is_running(exe: &Path) -> bool {
    exe.is_file() && std::fs::OpenOptions::new().write(true).open(exe).is_err()
}

fn wait_until_closed(exe: &Path, limit: Duration) -> bool {
    let start = Instant::now();
    while is_running(exe) {
        if start.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    true
}

fn remove(dir: &Path) -> Result<(), String> {
    let exe = dir.join(APP);
    if is_running(&exe) {
        // It finishes a backup or restore first, then closes.
        let _ = Command::new(&exe).arg("--quit").status();
        if !wait_until_closed(&exe, PATIENCE) {
            return Err("Checkpoint is still busy with a backup or restore. Wait until it's done, then try again.".into());
        }
    }
    if !dir.join(UNINSTALLER).is_file() {
        return Err("The files Windows needs to remove Checkpoint are missing. Install Checkpoint again, then uninstall it.".into());
    }
    // `_?=` makes it stay in place, so its end can be waited for; it then can't delete itself.
    match run_uninstaller(dir, &format!("/S _?={}", dir.display())) {
        Ok(Some(0)) if !exe.is_file() => {}
        Ok(_) => return Err("Windows couldn't remove all of Checkpoint's files. Close programs that use them, then try again.".into()),
        Err(e) => return Err(format!("The uninstaller couldn't start. Restart your PC, then try again. Details: {e}")),
    }
    let _ = std::fs::remove_file(dir.join(UNINSTALLER));
    let _ = std::fs::remove_dir(dir); // Only when nothing else is in it.
    Ok(())
}

/// Delete Checkpoint's settings, playtime and favorites. Returns false when some stayed.
fn remove_data(app: &tauri::AppHandle) -> bool {
    let (_, keep) = backup_folders(app);
    let mut all = true;
    for dir in data_dirs(app) {
        for path in removable(&dir, &keep) {
            let done = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
            all &= done.is_ok();
        }
        let _ = std::fs::remove_dir(&dir);
    }
    all
}

#[tauri::command]
async fn uninstall(app: tauri::AppHandle, installed: State<'_, Installed>, remove_settings: bool) -> Result<(), String> {
    let dir = installed.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // On a second try the program may be gone already.
        if dir.join(APP).is_file() || dir.join(UNINSTALLER).is_file() {
            remove(&dir)?;
        }
        if remove_settings && !remove_data(&app) {
            return Err("Checkpoint is removed, but some of its settings couldn't be deleted. Try again in a moment.".into());
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The installed copy that can be uninstalled with this window.
pub fn available() -> bool {
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    dir.is_some_and(|d| d.join(UNINSTALLER).is_file())
}

/// Settings › About › Uninstall Checkpoint…
#[tauri::command]
pub fn open_uninstaller() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().filter(|_| available()).ok_or("This copy of Checkpoint is portable. Delete its file to remove it.")?;
    open_copy(dir).map_err(|e| format!("The uninstall window couldn't open. Try again, or uninstall Checkpoint in Windows Settings. Details: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(list: &[&str]) -> Option<Step> {
        step(&list.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn windows_opens_the_window_and_installers_get_the_plain_uninstaller() {
        assert_eq!(of(&["Checkpoint.exe"]), None);
        assert_eq!(of(&["Checkpoint.exe", "--tray"]), None);
        assert_eq!(of(&["Checkpoint.exe", "--uninstall"]), Some(Step::Copy));
        assert_eq!(of(&["x.exe", "--uninstall", r"C:\Apps\My Checkpoint"]), Some(Step::Window(r"C:\Apps\My Checkpoint".into())));
        let handed = ["/P", r"_?=C:\Apps\My", "Checkpoint"];
        assert_eq!(of(&["x.exe", "--uninstall", handed[0], handed[1], handed[2]]), Some(Step::HandOver(handed.map(String::from).to_vec())));
        for flag in ["/S", "/s", "/UPDATE"] {
            assert_eq!(of(&["x.exe", "--uninstall", flag]), Some(Step::HandOver(vec![flag.into()])));
        }
    }
}
