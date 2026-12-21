use std::io::BufWriter;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use checkpoint_core::hotkey::{pad_combo, parse_shortcut, Shortcut};
use checkpoint_core::library::Settings;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindowBuilder};

use crate::extras::{screenshots_dir, Screenshot};
use crate::state::AppState;

pub const LABEL: &str = "overlay";
static VISIBLE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
pub struct Config {
    pub enabled: bool,
    pub shortcut: Option<Shortcut>,
    pub pad: Option<u16>,
}

static CONFIG: Mutex<Config> = Mutex::new(Config { enabled: true, shortcut: None, pad: None });

pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

static FRAME: Mutex<Option<Frame>> = Mutex::new(None);

pub fn config() -> Config {
    *CONFIG.lock().unwrap()
}

pub fn apply(settings: &Settings) {
    *CONFIG.lock().unwrap() = Config {
        enabled: settings.overlay_enabled,
        shortcut: parse_shortcut(&settings.overlay_shortcut),
        pad: pad_combo(&settings.overlay_pad),
    };
    platform::reload_hotkey();
}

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

fn target_monitor(app: &AppHandle) -> Option<tauri::Monitor> {
    app.cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())
}

pub fn show(app: &AppHandle) {
    if create(app).is_err() {
        return;
    }
    let Some(w) = app.get_webview_window(LABEL) else { return };
    platform::remember_foreground();
    if let Some(m) = target_monitor(app) {
        *FRAME.lock().unwrap() = platform::capture(m.position().x, m.position().y, m.size().width, m.size().height);
        let _ = w.set_position(PhysicalPosition::new(m.position().x, m.position().y));
        let _ = w.set_size(PhysicalSize::new(m.size().width, m.size().height));
    }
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
    *FRAME.lock().unwrap() = None;
    if restore_focus {
        platform::restore_foreground();
    }
}

pub fn toggle(app: &AppHandle) {
    if VISIBLE.load(Ordering::SeqCst) {
        hide(app, true);
    } else if config().enabled {
        show(app);
    }
}

fn shot_name(dir: &Path) -> String {
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    let mut name = format!("{stamp}.png");
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{stamp}-{n}.png");
        n += 1;
    }
    name
}

fn write_png(path: &Path, frame: &Frame) -> Result<(), String> {
    let mut rgb = Vec::with_capacity((frame.width * frame.height * 3) as usize);
    for px in frame.bgra.chunks_exact(4) {
        rgb.extend_from_slice(&[px[2], px[1], px[0]]);
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), frame.width, frame.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&rgb).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())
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

#[tauri::command]
pub async fn overlay_screenshot(app: AppHandle, state: State<'_, Arc<AppState>>, game_key: Option<String>) -> Result<Screenshot, String> {
    let dir = screenshots_dir(&state, game_key.as_deref());
    let shot = tauri::async_runtime::spawn_blocking(move || {
        let guard = FRAME.lock().unwrap();
        let frame = guard
            .as_ref()
            .ok_or_else(|| "Checkpoint couldn't capture the screen. Close the overlay and open it again.".to_string())?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let name = shot_name(&dir);
        let path = dir.join(&name);
        write_png(&path, frame)?;
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        Ok::<_, String>(Screenshot { name, path, taken: chrono::Utc::now(), size })
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = app.emit("screenshot-saved", ());
    Ok(shot)
}

pub fn start(app: AppHandle, settings: &Settings) {
    apply(settings);
    let _ = create(&app);
    platform::listen(app);
}

#[cfg(windows)]
mod platform {
    use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
    use std::time::{Duration, Instant};

    use tauri::AppHandle;

    use super::Frame;

    const MOD_NOREPEAT: u32 = 0x4000;
    const WM_HOTKEY: u32 = 0x0312;
    const WM_USER: u32 = 0x0400;
    const WM_APP_RELOAD: u32 = 0x8001;
    const PM_NOREMOVE: u32 = 0;
    const HOTKEY_ID: i32 = 0xC0DE;
    const HOLD: Duration = Duration::from_millis(350);
    const POLL: Duration = Duration::from_millis(40);
    const RETRY: Duration = Duration::from_secs(2);
    const SRCCOPY: u32 = 0x00CC_0020;

    static FOREGROUND: AtomicIsize = AtomicIsize::new(0);
    static HOTKEY_THREAD: AtomicU32 = AtomicU32::new(0);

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

    #[repr(C)]
    struct BitmapInfo {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bit_count: u16,
        compression: u32,
        size_image: u32,
        x_ppm: i32,
        y_ppm: i32,
        clr_used: u32,
        clr_important: u32,
        colors: [u32; 1],
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterHotKey(hwnd: isize, id: i32, modifiers: u32, vk: u32) -> i32;
        fn UnregisterHotKey(hwnd: isize, id: i32) -> i32;
        fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn PeekMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32, remove: u32) -> i32;
        fn PostThreadMessageW(thread: u32, msg: u32, wparam: usize, lparam: isize) -> i32;
        fn GetForegroundWindow() -> isize;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn IsWindow(hwnd: isize) -> i32;
        fn GetDC(hwnd: isize) -> isize;
        fn ReleaseDC(hwnd: isize, dc: isize) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThreadId() -> u32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(dc: isize) -> isize;
        fn CreateCompatibleBitmap(dc: isize, w: i32, h: i32) -> isize;
        fn SelectObject(dc: isize, obj: isize) -> isize;
        fn BitBlt(dst: isize, x: i32, y: i32, w: i32, h: i32, src: isize, sx: i32, sy: i32, rop: u32) -> i32;
        fn GetDIBits(dc: isize, bmp: isize, start: u32, lines: u32, bits: *mut u8, info: *mut BitmapInfo, usage: u32) -> i32;
        fn DeleteObject(obj: isize) -> i32;
        fn DeleteDC(dc: isize) -> i32;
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

    pub fn reload_hotkey() {
        let thread = HOTKEY_THREAD.load(Ordering::SeqCst);
        if thread != 0 {
            unsafe { PostThreadMessageW(thread, WM_APP_RELOAD, 0, 0) };
        }
    }

    pub fn capture(x: i32, y: i32, width: u32, height: u32) -> Option<Frame> {
        if width == 0 || height == 0 {
            return None;
        }
        let (w, h) = (width as i32, height as i32);
        unsafe {
            let screen = GetDC(0);
            if screen == 0 {
                return None;
            }
            let mem = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(mem, bmp);
            let copied = BitBlt(mem, 0, 0, w, h, screen, x, y, SRCCOPY) != 0;
            SelectObject(mem, old);
            let mut info = BitmapInfo {
                size: 40,
                width: w,
                height: -h,
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                x_ppm: 0,
                y_ppm: 0,
                clr_used: 0,
                clr_important: 0,
                colors: [0],
            };
            let mut bgra = vec![0u8; (width * height * 4) as usize];
            let lines = if copied { GetDIBits(mem, bmp, 0, height, bgra.as_mut_ptr(), &mut info, 0) } else { 0 };
            DeleteObject(bmp);
            DeleteDC(mem);
            ReleaseDC(0, screen);
            (lines == h).then_some(Frame { width, height, bgra })
        }
    }

    fn register() {
        let c = super::config();
        unsafe { UnregisterHotKey(0, HOTKEY_ID) };
        if let (true, Some(s)) = (c.enabled, c.shortcut) {
            unsafe { RegisterHotKey(0, HOTKEY_ID, s.modifiers | MOD_NOREPEAT, s.key) };
        }
    }

    pub fn listen(app: AppHandle) {
        let keys = app.clone();
        std::thread::spawn(move || unsafe {
            let mut msg: Msg = std::mem::zeroed();
            PeekMessageW(&mut msg, 0, WM_USER, WM_USER, PM_NOREMOVE);
            HOTKEY_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
            register();
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                if msg.message == WM_APP_RELOAD {
                    register();
                } else if msg.message == WM_HOTKEY && msg.wparam as i32 == HOTKEY_ID {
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
                let c = super::config();
                let Some(mask) = c.pad.filter(|_| c.enabled) else {
                    held_since = [None; 4];
                    fired = [false; 4];
                    std::thread::sleep(RETRY);
                    continue;
                };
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
                    if state.gamepad.buttons & mask != mask {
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
    pub fn reload_hotkey() {}
    pub fn capture(_x: i32, _y: i32, _w: u32, _h: u32) -> Option<super::Frame> {
        None
    }
    pub fn listen(_app: tauri::AppHandle) {}
}
