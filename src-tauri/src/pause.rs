//! Freezes running games while the overlay or console mode is in front, so the controller
//! and keyboard only reach Checkpoint (`checkpoint_core::pause` decides which programs).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, State};

use crate::state::AppState;

/// Console mode is on (it only counts while its window is in front).
static CONSOLE: AtomicBool = AtomicBool::new(false);
/// Set by [`release`]: nothing is frozen before this moment.
static NOT_BEFORE: Mutex<Option<Instant>> = Mutex::new(None);
static CLOSING: AtomicBool = AtomicBool::new(false);

/// How long a game brought to the front from console mode gets to appear.
const HANDOVER: Duration = Duration::from_secs(4);

#[tauri::command]
pub fn set_console_mode(on: bool) {
    CONSOLE.store(on, Ordering::SeqCst);
}

/// "Pause this game" or "don't", for one game; `None` follows the setting.
#[tauri::command]
pub async fn set_game_pause(app: AppHandle, state: State<'_, Arc<AppState>>, game_key: String, pause: Option<bool>) -> Result<(), String> {
    let mut choices = state.store.load_pause_games();
    match pause {
        Some(p) => choices.insert(game_key, p),
        None => choices.remove(&game_key),
    };
    state.store.save_pause_games(&choices).map_err(|e| e.to_string())?;
    let _ = app.emit("library-updated", ());
    Ok(())
}

/// Let every frozen game go on. It is frozen again if Checkpoint is still in front.
pub fn any_frozen() -> bool {
    platform::any_frozen()
}

pub fn release() {
    hold_off(Duration::ZERO);
}

/// Let every frozen game go on because one of them is coming to the front.
pub fn hand_over() {
    hold_off(HANDOVER);
}

/// Checkpoint is closing: let every game go on, for good.
pub fn release_for_good() {
    CLOSING.store(true, Ordering::SeqCst);
    platform::resume_all();
}

fn hold_off(time: Duration) {
    if let Ok(mut t) = NOT_BEFORE.lock() {
        *t = Some(Instant::now() + time);
    }
    platform::resume_all();
}

pub fn start(state: Arc<AppState>) {
    platform::start(state);
}

/// A game frozen by a Checkpoint that was ended from Task Manager would stay frozen, so
/// what is frozen is also written down and let go at the next start.
#[derive(serde::Serialize, serde::Deserialize)]
struct Frozen {
    pid: u32,
    program: PathBuf,
}

#[cfg(windows)]
mod platform {
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::{Duration, Instant};

    use checkpoint_core::pause::{to_pause, Window};

    use super::{Frozen, CLOSING, CONSOLE, NOT_BEFORE};
    use crate::focus::program_of;
    use crate::state::AppState;

    const TICK: Duration = Duration::from_millis(100);
    const PROCESS_SUSPEND_RESUME: u32 = 0x0800;
    const MONITOR_DEFAULTTONEAREST: u32 = 2;

    /// Process id and handle of each frozen program.
    static FROZEN: Mutex<Vec<(u32, isize)>> = Mutex::new(Vec::new());
    static NOTE: OnceLock<PathBuf> = OnceLock::new();

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct MonitorInfo {
        size: u32,
        monitor: Rect,
        work: Rect,
        flags: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        fn EnumWindows(callback: extern "system" fn(isize, isize) -> i32, lparam: isize) -> i32;
        fn IsWindow(hwnd: isize) -> i32;
        fn IsWindowVisible(hwnd: isize) -> i32;
        fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        fn MonitorFromWindow(hwnd: isize, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcessId() -> u32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn CloseHandle(handle: isize) -> i32;
    }

    #[link(name = "ntdll")]
    extern "system" {
        fn NtSuspendProcess(process: isize) -> i32;
        fn NtResumeProcess(process: isize) -> i32;
    }

    fn pid_of(hwnd: isize) -> u32 {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        pid
    }

    fn covers_screen(hwnd: isize) -> bool {
        let mut info = MonitorInfo { size: std::mem::size_of::<MonitorInfo>() as u32, monitor: Rect::default(), work: Rect::default(), flags: 0 };
        let mut r = Rect::default();
        unsafe {
            if GetWindowRect(hwnd, &mut r) == 0 || GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
                return false;
            }
        }
        let m = info.monitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }

    extern "system" fn visit(hwnd: isize, lparam: isize) -> i32 {
        let found = unsafe { &mut *(lparam as *mut Vec<isize>) };
        if unsafe { IsWindowVisible(hwnd) } != 0 {
            found.push(hwnd);
        }
        1
    }

    fn windows(in_front: isize, front: &HashMap<isize, u64>) -> Vec<Window> {
        let mut found: Vec<isize> = Vec::new();
        unsafe { EnumWindows(visit, &mut found as *mut Vec<isize> as isize) };
        let own = unsafe { GetCurrentProcessId() };
        let mut programs: HashMap<u32, Option<PathBuf>> = HashMap::new();
        found
            .into_iter()
            .filter_map(|hwnd| {
                let pid = pid_of(hwnd);
                if pid == 0 || pid == own {
                    return None;
                }
                let program = programs.entry(pid).or_insert_with(|| program_of(pid)).clone()?;
                Some(Window {
                    pid,
                    program,
                    in_front: hwnd == in_front,
                    front_ms: front.get(&hwnd).copied().unwrap_or(0),
                    covers_screen: covers_screen(hwnd),
                })
            })
            .collect()
    }

    fn freeze(state: &AppState, in_front: isize, front: &HashMap<isize, u64>) {
        let games: Vec<(String, PathBuf)> =
            state.scanned.lock().unwrap().iter().map(|g| (g.info.key.clone(), g.info.install_dir.clone())).collect();
        let windows = windows(in_front, front);
        let pids = to_pause(&windows, &games, state.settings().pause_games, &state.store.load_pause_games());
        let mut frozen = FROZEN.lock().unwrap();
        for pid in pids {
            if frozen.iter().any(|(p, _)| *p == pid) {
                continue;
            }
            unsafe {
                let process = OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid);
                if process == 0 {
                    continue; // Runs as administrator, or its anti-cheat protects it.
                }
                if NtSuspendProcess(process) >= 0 {
                    frozen.push((pid, process));
                } else {
                    CloseHandle(process);
                }
            }
        }
        if let (Some(note), false) = (NOTE.get(), frozen.is_empty()) {
            let list: Vec<Frozen> = windows
                .iter()
                .filter(|w| frozen.iter().any(|(p, _)| *p == w.pid))
                .map(|w| Frozen { pid: w.pid, program: w.program.clone() })
                .collect();
            let _ = std::fs::write(note, serde_json::to_vec(&list).unwrap_or_default());
        }
    }

    /// Whether a program is frozen now.
    pub fn any_frozen() -> bool {
        FROZEN.lock().map(|f| !f.is_empty()).unwrap_or(false)
    }

    pub fn resume_all() {
        // From the panic hook too: never wait for a lock this thread may already hold.
        for _ in 0..50 {
            if let Ok(mut frozen) = FROZEN.try_lock() {
                if frozen.is_empty() {
                    return;
                }
                for (_, process) in frozen.drain(..) {
                    unsafe {
                        NtResumeProcess(process);
                        CloseHandle(process);
                    }
                }
                if let Some(note) = NOTE.get() {
                    let _ = std::fs::remove_file(note);
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn resume_left_over(note: &std::path::Path) {
        let Ok(text) = std::fs::read(note) else { return };
        for f in serde_json::from_slice::<Vec<Frozen>>(&text).unwrap_or_default() {
            if program_of(f.pid).as_deref() != Some(f.program.as_path()) {
                continue;
            }
            unsafe {
                let process = OpenProcess(PROCESS_SUSPEND_RESUME, 0, f.pid);
                if process != 0 {
                    NtResumeProcess(process);
                    CloseHandle(process);
                }
            }
        }
        let _ = std::fs::remove_file(note);
    }

    pub fn start(state: Arc<AppState>) {
        let note = state.store.dir.join("paused.json");
        resume_left_over(&note);
        let _ = NOTE.set(note);
        std::thread::spawn(move || {
            let own = unsafe { GetCurrentProcessId() };
            let mut front: HashMap<isize, u64> = HashMap::new();
            // How many looks in a row Checkpoint was in front, and the window before it.
            let mut looks = 0u32;
            let mut before = 0isize;
            loop {
                std::thread::sleep(TICK);
                if CLOSING.load(Ordering::SeqCst) {
                    resume_all();
                    return;
                }
                let hwnd = unsafe { GetForegroundWindow() };
                let mine = hwnd != 0 && pid_of(hwnd) == own;
                if hwnd != 0 && !mine {
                    if !front.contains_key(&hwnd) {
                        front.retain(|w, _| unsafe { IsWindow(*w) } != 0);
                    }
                    *front.entry(hwnd).or_default() += TICK.as_millis() as u64;
                    before = hwnd;
                }
                let overlay = crate::overlay::is_open();
                let wanted = overlay || (mine && CONSOLE.load(Ordering::SeqCst));
                let held_off = NOT_BEFORE.lock().unwrap().is_some_and(|t| Instant::now() < t);
                if !wanted || held_off {
                    if looks > 0 {
                        resume_all();
                    }
                    looks = 0;
                    if !wanted && !held_off {
                        *NOT_BEFORE.lock().unwrap() = None;
                    }
                    continue;
                }
                // A release since the last look starts over.
                if NOT_BEFORE.lock().unwrap().take().is_some() {
                    looks = 0;
                }
                looks = looks.saturating_add(1);
                // The second look: the game had a moment to notice it lost the focus, so no
                // key stays pressed in it.
                if looks == 2 {
                    freeze(&state, before, &front);
                }
            }
        });
    }
}

#[cfg(not(windows))]
mod platform {
    use std::sync::Arc;

    use super::{Frozen, CLOSING, CONSOLE, NOT_BEFORE};
    use crate::state::AppState;

    pub fn any_frozen() -> bool {
        false
    }
    pub fn resume_all() {}
    pub fn start(_state: Arc<AppState>) {
        let _ = (&CLOSING, &CONSOLE, &NOT_BEFORE, std::mem::size_of::<Frozen>(), crate::overlay::is_open());
    }
}
