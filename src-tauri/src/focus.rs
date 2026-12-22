use std::path::PathBuf;
use std::sync::Arc;

use tauri::State;

use crate::state::AppState;

#[tauri::command]
pub async fn focus_game(state: State<'_, Arc<AppState>>, game_key: String) -> Result<bool, String> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let game = st.find_scanned(&game_key).ok_or_else(|| "This game is no longer in the library. Scan again.".to_string())?;
        // The button that asked for it isn't the game's to handle, and a frozen game can't come forward.
        crate::overlay::wait_for_release();
        crate::pause::hand_over();
        Ok(bring_forward(game.info.install_dir))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(windows)]
fn bring_forward(dir: PathBuf) -> bool {
    platform::bring_forward(dir)
}

#[cfg(not(windows))]
fn bring_forward(_dir: PathBuf) -> bool {
    false
}

#[cfg(windows)]
pub use platform::program_of;

#[cfg(windows)]
mod platform {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use checkpoint_core::switch::is_inside;

    const GW_OWNER: u32 = 4;
    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_TOOLWINDOW: isize = 0x80;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const SW_RESTORE: i32 = 9;
    const SW_SHOW: i32 = 5;

    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(callback: extern "system" fn(isize, isize) -> i32, lparam: isize) -> i32;
        fn IsWindowVisible(hwnd: isize) -> i32;
        fn GetWindow(hwnd: isize, cmd: u32) -> isize;
        fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
        fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        fn IsIconic(hwnd: isize) -> i32;
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn QueryFullProcessImageNameW(process: isize, flags: u32, name: *mut u16, size: *mut u32) -> i32;
        fn CloseHandle(handle: isize) -> i32;
    }

    struct Search {
        dir: PathBuf,
        games: HashMap<u32, bool>,
        best: isize,
        size: i64,
    }

    pub fn program_of(pid: u32) -> Option<PathBuf> {
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process == 0 {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len) != 0;
            CloseHandle(process);
            ok.then(|| PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
        }
    }

    extern "system" fn visit(hwnd: isize, lparam: isize) -> i32 {
        let search = unsafe { &mut *(lparam as *mut Search) };
        unsafe {
            if IsWindowVisible(hwnd) == 0 || GetWindow(hwnd, GW_OWNER) != 0 || GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW != 0 {
                return 1;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            let dir = search.dir.clone();
            let game = *search.games.entry(pid).or_insert_with(|| program_of(pid).is_some_and(|exe| is_inside(&exe, &dir)));
            if !game {
                return 1;
            }
            let mut r = Rect::default();
            GetWindowRect(hwnd, &mut r);
            let size = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
            if search.best == 0 || size > search.size {
                search.best = hwnd;
                search.size = size;
            }
        }
        1
    }

    pub fn bring_forward(dir: PathBuf) -> bool {
        if dir.as_os_str().is_empty() {
            return false;
        }
        let mut search = Search { dir, games: HashMap::new(), best: 0, size: 0 };
        unsafe {
            EnumWindows(visit, &mut search as *mut Search as isize);
            if search.best == 0 {
                return false;
            }
            ShowWindow(search.best, if IsIconic(search.best) != 0 { SW_RESTORE } else { SW_SHOW });
            SetForegroundWindow(search.best) != 0
        }
    }
}
