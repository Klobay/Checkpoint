use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "overlay";
static VISIBLE: AtomicBool = AtomicBool::new(false);

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    if app.get_webview_window(LABEL).is_some() {
        return Ok(());
    }
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("Checkpoint overlay")
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .focused(false)
        .visible(false)
        .initialization_script("window.__CHECKPOINT_OVERLAY__ = true;")
        .build()?;
    Ok(())
}

fn cover_screen(app: &AppHandle, w: &tauri::WebviewWindow) {
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(m) = monitor {
        let _ = w.set_position(PhysicalPosition::new(m.position().x, m.position().y));
        let _ = w.set_size(PhysicalSize::new(m.size().width, m.size().height));
    }
}

pub fn show(app: &AppHandle) {
    if create(app).is_err() {
        return;
    }
    let Some(w) = app.get_webview_window(LABEL) else { return };
    platform::remember_foreground();
    cover_screen(app, &w);
    let _ = w.show();
    let _ = w.set_always_on_top(true);
    let _ = w.set_focus();
    VISIBLE.store(true, Ordering::SeqCst);
    let _ = app.emit_to(LABEL, "overlay-shown", ());
}

pub fn hide(app: &AppHandle, restore_focus: bool) {
    let Some(w) = app.get_webview_window(LABEL) else { return };
    if !VISIBLE.swap(false, Ordering::SeqCst) {
        return;
    }
    let _ = app.emit_to(LABEL, "overlay-hidden", ());
    let _ = w.hide();
    if restore_focus {
        platform::restore_foreground();
    }
}

pub fn toggle(app: &AppHandle) {
    if VISIBLE.load(Ordering::SeqCst) {
        hide(app, true);
    } else {
        show(app);
    }
}

#[tauri::command]
pub fn overlay_toggle(app: AppHandle) {
    toggle(&app);
}

#[tauri::command]
pub fn overlay_hide(app: AppHandle) {
    hide(&app, true);
}

#[tauri::command]
pub fn overlay_open_main(app: AppHandle, game_key: Option<String>) {
    hide(&app, false);
    crate::show_main(&app);
    if let Some(key) = game_key {
        let _ = app.emit_to("main", "overlay-open-game", key);
    }
}

pub fn start(app: AppHandle) {
    let _ = create(&app);
    platform::listen(app);
}

#[cfg(windows)]
mod platform {
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::time::{Duration, Instant};

    use tauri::AppHandle;

    const MOD_SHIFT: u32 = 0x0004;
    const MOD_NOREPEAT: u32 = 0x4000;
    const VK_F1: u32 = 0x70;
    const WM_HOTKEY: u32 = 0x0312;
    const HOTKEY_ID: i32 = 0xC0DE;
    const XINPUT_BACK: u16 = 0x0020;
    const XINPUT_START: u16 = 0x0010;
    const HOLD: Duration = Duration::from_millis(350);
    const POLL: Duration = Duration::from_millis(40);
    const RETRY: Duration = Duration::from_secs(2);

    static FOREGROUND: AtomicIsize = AtomicIsize::new(0);

    #[repr(C)]
    struct Msg {
        hwnd: isize,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: [i32; 2],
        private: u32,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Gamepad {
        buttons: u16,
        left_trigger: u8,
        right_trigger: u8,
        thumb_lx: i16,
        thumb_ly: i16,
        thumb_rx: i16,
        thumb_ry: i16,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct State {
        packet: u32,
        gamepad: Gamepad,
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterHotKey(hwnd: isize, id: i32, modifiers: u32, vk: u32) -> i32;
        fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn GetForegroundWindow() -> isize;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn IsWindow(hwnd: isize) -> i32;
    }

    #[link(name = "xinput1_4", kind = "raw-dylib")]
    extern "system" {
        fn XInputGetState(index: u32, state: *mut State) -> u32;
    }

    pub fn remember_foreground() {
        let hwnd = unsafe { GetForegroundWindow() };
        FOREGROUND.store(hwnd, Ordering::SeqCst);
    }

    pub fn restore_foreground() {
        let hwnd = FOREGROUND.swap(0, Ordering::SeqCst);
        if hwnd != 0 && unsafe { IsWindow(hwnd) } != 0 {
            unsafe { SetForegroundWindow(hwnd) };
        }
    }

    pub fn listen(app: AppHandle) {
        let keys = app.clone();
        std::thread::spawn(move || unsafe {
            if RegisterHotKey(0, HOTKEY_ID, MOD_SHIFT | MOD_NOREPEAT, VK_F1) == 0 {
                return;
            }
            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                if msg.message == WM_HOTKEY && msg.wparam as i32 == HOTKEY_ID {
                    let app = keys.clone();
                    let _ = keys.run_on_main_thread(move || super::toggle(&app));
                }
            }
        });
        std::thread::spawn(move || {
            let mut connected = [true; 4];
            let mut next_try = [Instant::now(); 4];
            let mut held_since: [Option<Instant>; 4] = [None; 4];
            let mut fired = [false; 4];
            loop {
                std::thread::sleep(POLL);
                let now = Instant::now();
                for i in 0..4 {
                    if !connected[i] && now < next_try[i] {
                        continue;
                    }
                    let mut state = State::default();
                    let ok = unsafe { XInputGetState(i as u32, &mut state) } == 0;
                    connected[i] = ok;
                    if !ok {
                        next_try[i] = now + RETRY;
                        held_since[i] = None;
                        fired[i] = false;
                        continue;
                    }
                    let both = state.gamepad.buttons & (XINPUT_BACK | XINPUT_START) == XINPUT_BACK | XINPUT_START;
                    if !both {
                        held_since[i] = None;
                        fired[i] = false;
                        continue;
                    }
                    let since = *held_since[i].get_or_insert(now);
                    if !fired[i] && now.duration_since(since) >= HOLD {
                        fired[i] = true;
                        let handle = app.clone();
                        let _ = app.run_on_main_thread(move || super::toggle(&handle));
                    }
                }
            }
        });
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn remember_foreground() {}
    pub fn restore_foreground() {}
    pub fn listen(_app: tauri::AppHandle) {}
}
