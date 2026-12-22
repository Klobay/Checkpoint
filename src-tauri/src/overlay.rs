use std::io::BufWriter;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use checkpoint_core::hotkey::{pad_combo, parse_shortcut, Shortcut};
use checkpoint_core::library::Settings;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindowBuilder};

use crate::extras::{screenshots_dir, Screenshot};
use crate::state::AppState;

pub const LABEL: &str = "overlay";
static VISIBLE: AtomicBool = AtomicBool::new(false);
static HIDING: AtomicBool = AtomicBool::new(false);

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

pub struct Capture {
    pub screen: Frame,
    pub shot: Area,
}

static CAPTURE: Mutex<Option<Capture>> = Mutex::new(None);
static CAPTURE_ID: AtomicU32 = AtomicU32::new(0);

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

#[derive(Clone, Copy)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

fn cursor_monitor(app: &AppHandle) -> Option<Area> {
    let m = app
        .cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())?;
    Some(Area { x: m.position().x, y: m.position().y, width: m.size().width, height: m.size().height })
}

pub fn show(app: &AppHandle) {
    if create(app).is_err() {
        return;
    }
    let Some(w) = app.get_webview_window(LABEL) else { return };
    platform::exclude_from_capture(&w);
    let (monitor, capture) = match platform::game_screen() {
        Some(found) => found,
        None => (cursor_monitor(app), None),
    };
    let frame_id = capture.is_some().then(|| CAPTURE_ID.fetch_add(1, Ordering::SeqCst) + 1);
    *CAPTURE.lock().unwrap() = capture;
    if let Some(m) = monitor {
        let _ = w.set_position(PhysicalPosition::new(m.x, m.y));
        let _ = w.set_size(PhysicalSize::new(m.width, m.height));
    }
    let _ = w.show();
    let _ = w.set_always_on_top(true);
    let _ = w.set_focus();
    VISIBLE.store(true, Ordering::SeqCst);
    let _ = app.emit("overlay-shown", frame_id);
}

/// Open, or closing and still keeping the game from the button that closes it.
pub fn is_open() -> bool {
    VISIBLE.load(Ordering::SeqCst) || HIDING.load(Ordering::SeqCst)
}

/// Wait until no button is held, so the press that brings a game back isn't its first input.
pub fn wait_for_release() {
    platform::wait_for_release(RELEASE_WAIT);
}

pub fn frame_bmp() -> Option<Vec<u8>> {
    let guard = CAPTURE.lock().unwrap();
    let f = &guard.as_ref()?.screen;
    let size = 54 + f.bgra.len();
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(size as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(f.width as i32).to_le_bytes());
    out.extend_from_slice(&(-(f.height as i32)).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    out.extend_from_slice(&f.bgra);
    Some(out)
}

fn crop(frame: &Frame, area: Area) -> Frame {
    let x = (area.x.max(0) as u32).min(frame.width);
    let y = (area.y.max(0) as u32).min(frame.height);
    let width = area.width.min(frame.width - x).max(1);
    let height = area.height.min(frame.height - y).max(1);
    if x == 0 && y == 0 && width == frame.width && height == frame.height {
        return Frame { width, height, bgra: frame.bgra.clone() };
    }
    let mut bgra = Vec::with_capacity((width * height * 4) as usize);
    for row in y..y + height {
        let start = ((row * frame.width + x) * 4) as usize;
        bgra.extend_from_slice(&frame.bgra[start..start + (width * 4) as usize]);
    }
    Frame { width, height, bgra }
}

const RELEASE_WAIT: std::time::Duration = std::time::Duration::from_millis(2000);

pub fn hide(app: &AppHandle, restore_focus: bool) {
    if app.get_webview_window(LABEL).is_none() || !VISIBLE.load(Ordering::SeqCst) {
        return;
    }
    // In this order the overlay never looks closed in between.
    HIDING.store(true, Ordering::SeqCst);
    VISIBLE.store(false, Ordering::SeqCst);
    let handle = app.clone();
    std::thread::spawn(move || {
        platform::wait_for_release(RELEASE_WAIT);
        let app = handle.clone();
        let done = handle.run_on_main_thread(move || finish_hide(&app, restore_focus));
        if done.is_err() {
            HIDING.store(false, Ordering::SeqCst);
        }
    });
}

fn finish_hide(app: &AppHandle, restore_focus: bool) {
    HIDING.store(false, Ordering::SeqCst);
    crate::pause::release();
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.hide();
    }
    *CAPTURE.lock().unwrap() = None;
    let _ = app.emit("overlay-hidden", ());
    if restore_focus {
        platform::restore_foreground();
    }
}

pub fn toggle(app: &AppHandle) {
    if HIDING.load(Ordering::SeqCst) {
        return;
    }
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

const THUMB_WIDTH: u32 = 480;

fn thumbnail(frame: &Frame) -> Frame {
    let width = THUMB_WIDTH.min(frame.width).max(1);
    let height = ((frame.height as u64 * width as u64) / frame.width.max(1) as u64).max(1) as u32;
    let mut bgra = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        let y0 = (y as u64 * frame.height as u64 / height as u64) as u32;
        let y1 = (((y + 1) as u64 * frame.height as u64 / height as u64) as u32).max(y0 + 1).min(frame.height);
        for x in 0..width {
            let x0 = (x as u64 * frame.width as u64 / width as u64) as u32;
            let x1 = (((x + 1) as u64 * frame.width as u64 / width as u64) as u32).max(x0 + 1).min(frame.width);
            let mut sum = [0u32; 3];
            let mut n = 0u32;
            for sy in (y0..y1).step_by(2) {
                for sx in (x0..x1).step_by(2) {
                    let i = ((sy * frame.width + sx) * 4) as usize;
                    sum[0] += frame.bgra[i] as u32;
                    sum[1] += frame.bgra[i + 1] as u32;
                    sum[2] += frame.bgra[i + 2] as u32;
                    n += 1;
                }
            }
            let n = n.max(1);
            bgra.extend_from_slice(&[(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8, 255]);
        }
    }
    Frame { width, height, bgra }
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
pub fn overlay_hide(app: AppHandle, restore_focus: Option<bool>) {
    hide(&app, restore_focus.unwrap_or(true));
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
    let thumbs = crate::extras::thumbs_dir(&state, game_key.as_deref());
    let shot = tauri::async_runtime::spawn_blocking(move || {
        let frame = CAPTURE
            .lock()
            .unwrap()
            .as_ref()
            .map(|c| crop(&c.screen, c.shot))
            .ok_or_else(|| "Checkpoint couldn't capture the screen. Close the overlay and open it again.".to_string())?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let name = shot_name(&dir);
        let path = dir.join(&name);
        write_png(&path, &frame)?;
        if std::fs::create_dir_all(&thumbs).is_ok() {
            let _ = write_png(&thumbs.join(crate::extras::thumb_name(&name)), &thumbnail(&frame));
        }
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

    use checkpoint_core::hotkey::HoldGate;
    use tauri::AppHandle;

    use super::{Area, Capture, Frame};

    const MOD_NOREPEAT: u32 = 0x4000;
    const WM_HOTKEY: u32 = 0x0312;
    const WM_USER: u32 = 0x0400;
    const WM_APP_RELOAD: u32 = 0x8001;
    const PM_NOREMOVE: u32 = 0;
    const HOTKEY_ID: i32 = 0xC0DE;
    const POLL: Duration = Duration::from_millis(40);
    const RETRY: Duration = Duration::from_secs(2);
    const SRCCOPY: u32 = 0x00CC_0020;

    static FOREGROUND: AtomicIsize = AtomicIsize::new(0);
    const SW_RESTORE: i32 = 9;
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

    const MONITOR_DEFAULTTOPRIMARY: u32 = 1;
    const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x11;
    const PER_MONITOR_AWARE_V2: isize = -4;
    const SHELL_CLASSES: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmGetWindowAttribute(hwnd: isize, attr: u32, value: *mut Rect, size: u32) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn MonitorFromWindow(hwnd: isize, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
        fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        fn GetClassNameW(hwnd: isize, name: *mut u16, max: i32) -> i32;
        fn IsIconic(hwnd: isize) -> i32;
        fn SetWindowDisplayAffinity(hwnd: isize, affinity: u32) -> i32;
        fn SetThreadDpiAwarenessContext(context: isize) -> isize;
        fn RegisterHotKey(hwnd: isize, id: i32, modifiers: u32, vk: u32) -> i32;
        fn UnregisterHotKey(hwnd: isize, id: i32) -> i32;
        fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn PeekMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32, remove: u32) -> i32;
        fn PostThreadMessageW(thread: u32, msg: u32, wparam: usize, lparam: isize) -> i32;
        fn GetForegroundWindow() -> isize;
        fn GetAsyncKeyState(vk: i32) -> i16;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn IsWindow(hwnd: isize) -> i32;
        fn GetDC(hwnd: isize) -> isize;
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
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

    fn class_name(hwnd: isize) -> String {
        let mut buf = [0u16; 64];
        let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    fn area(r: Rect) -> Option<Area> {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        (w > 0 && h > 0).then_some(Area { x: r.left, y: r.top, width: w as u32, height: h as u32 })
    }

    fn intersect(a: Rect, b: Rect) -> Rect {
        Rect { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.min(b.right), bottom: a.bottom.min(b.bottom) }
    }

    pub fn game_screen() -> Option<(Option<Area>, Option<Capture>)> {
        unsafe {
            let previous = SetThreadDpiAwarenessContext(PER_MONITOR_AWARE_V2);
            let fg = GetForegroundWindow();
            FOREGROUND.store(fg, Ordering::SeqCst);
            let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTOPRIMARY);
            let mut info = MonitorInfo { size: std::mem::size_of::<MonitorInfo>() as u32, monitor: Rect::default(), work: Rect::default(), flags: 0 };
            let found = monitor != 0 && GetMonitorInfoW(monitor, &mut info) != 0;
            let result = if found {
                let screen = info.monitor;
                let mut window = Rect::default();
                let has_window = fg != 0
                    && IsIconic(fg) == 0
                    && !SHELL_CLASSES.contains(&class_name(fg).as_str())
                    && (DwmGetWindowAttribute(fg, DWMWA_EXTENDED_FRAME_BOUNDS, &mut window, std::mem::size_of::<Rect>() as u32) == 0
                        || GetWindowRect(fg, &mut window) != 0);
                let monitor = area(screen);
                let shot = has_window
                    .then(|| area(intersect(window, screen)))
                    .flatten()
                    .map(|a| Area { x: a.x - screen.left, y: a.y - screen.top, ..a });
                let captured = monitor.and_then(|m| capture(m.x, m.y, m.width, m.height)).map(|f| Capture {
                    shot: shot.unwrap_or(Area { x: 0, y: 0, width: f.width, height: f.height }),
                    screen: f,
                });
                Some((monitor, captured))
            } else {
                None
            };
            if previous != 0 {
                SetThreadDpiAwarenessContext(previous);
            }
            result
        }
    }

    pub fn exclude_from_capture(w: &tauri::WebviewWindow) {
        if let Ok(hwnd) = w.hwnd() {
            unsafe { SetWindowDisplayAffinity(hwnd.0 as isize, WDA_EXCLUDEFROMCAPTURE) };
        }
    }

    const STICK_DEAD: i16 = 8000;
    const TRIGGER_DEAD: u8 = 30;
    const RELEASE_KEYS: [i32; 5] = [0x1B, 0x0D, 0x20, 0x08, 0x70];

    fn anything_held() -> bool {
        let pad = (0..4u32).any(|i| {
            let mut s = State::default();
            if unsafe { XInputGetState(i, &mut s) } != 0 {
                return false;
            }
            let g = s.gamepad;
            let stick = |v: i16| v.saturating_abs() > STICK_DEAD;
            g.buttons != 0
                || g.left_trigger > TRIGGER_DEAD
                || g.right_trigger > TRIGGER_DEAD
                || stick(g.thumb_lx)
                || stick(g.thumb_ly)
                || stick(g.thumb_rx)
                || stick(g.thumb_ry)
        });
        pad || raw_pads::held().iter().any(|(_, b)| *b != 0) || RELEASE_KEYS.iter().any(|&vk| unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000 != 0)
    }

    pub fn wait_for_release(limit: Duration) {
        let start = Instant::now();
        while start.elapsed() < limit && anything_held() {
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    pub fn restore_foreground() {
        let hwnd = FOREGROUND.swap(0, Ordering::SeqCst);
        if hwnd != 0 && unsafe { IsWindow(hwnd) } != 0 {
            unsafe {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd);
            }
        }
    }

    pub fn reload_hotkey() {
        let thread = HOTKEY_THREAD.load(Ordering::SeqCst);
        if thread != 0 {
            unsafe { PostThreadMessageW(thread, WM_APP_RELOAD, 0, 0) };
        }
    }

    fn capture(x: i32, y: i32, width: u32, height: u32) -> Option<Frame> {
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
        std::thread::spawn(raw_pads::listen);
        std::thread::spawn(move || {
            let mut connected = [true; 4];
            let mut next_try = [Instant::now(); 4];
            let mut gate = HoldGate::default();
            let mut raw_before: Vec<u32> = Vec::new();
            loop {
                std::thread::sleep(POLL);
                let c = super::config();
                let Some(mask) = c.pad.filter(|_| c.enabled) else {
                    gate = HoldGate::default();
                    std::thread::sleep(RETRY);
                    continue;
                };
                let now = Instant::now();
                let mut fired = false;
                for i in 0..4 {
                    if !connected[i] && now < next_try[i] {
                        continue;
                    }
                    let mut state = State::default();
                    connected[i] = unsafe { XInputGetState(i as u32, &mut state) } == 0;
                    if connected[i] {
                        fired |= gate.update(i as u32, state.gamepad.buttons, mask, now);
                    } else {
                        next_try[i] = now + RETRY;
                        gate.forget(i as u32);
                    }
                }
                // Read from what each controller last sent: over Bluetooth, a button that
                // stays held may not send anything new.
                let raw = raw_pads::held();
                for (id, buttons) in &raw {
                    fired |= gate.update(*id, *buttons, mask, now);
                }
                for id in raw_before.iter().filter(|id| !raw.iter().any(|(r, _)| r == *id)) {
                    gate.forget(*id);
                }
                raw_before = raw.into_iter().map(|(id, _)| id).collect();
                if fired {
                    let handle = app.clone();
                    let _ = app.run_on_main_thread(move || super::toggle(&handle));
                }
            }
        });
    }

    /// PlayStation controllers, which XInput doesn't know. Raw Input delivers what they send
    /// also while a game is in front.
    mod raw_pads {
        use std::collections::HashMap;
        use std::ffi::c_void;
        use std::sync::{LazyLock, Mutex};

        use checkpoint_core::pad_report::{buttons, SONY};

        use super::Msg;

        const HWND_MESSAGE: isize = -3;
        const WM_INPUT_DEVICE_CHANGE: u32 = 0x00FE;
        const WM_INPUT: u32 = 0x00FF;
        const GIDC_REMOVAL: usize = 2;
        const RIDEV_INPUTSINK: u32 = 0x0100;
        const RIDEV_DEVNOTIFY: u32 = 0x2000;
        const RID_INPUT: u32 = 0x1000_0003;
        const RIDI_DEVICEINFO: u32 = 0x2000_000B;
        const RIM_TYPEHID: u32 = 2;
        const GENERIC_DESKTOP: u16 = 1;
        const JOYSTICK: u16 = 4;
        const GAMEPAD: u16 = 5;
        /// Keeps these ids apart from XInput's 0 to 3.
        const RAW: u32 = 0x8000_0000;

        struct Pad {
            pid: u16,
            buttons: u16,
        }

        /// By device handle; `None` for controllers that aren't PlayStation ones.
        static PADS: LazyLock<Mutex<HashMap<isize, Option<Pad>>>> = LazyLock::new(Default::default);

        #[repr(C)]
        struct RawInputDevice {
            usage_page: u16,
            usage: u16,
            flags: u32,
            target: isize,
        }

        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Header {
            kind: u32,
            size: u32,
            device: isize,
            wparam: usize,
        }

        #[repr(C)]
        #[derive(Default)]
        struct DeviceInfo {
            size: u32,
            kind: u32,
            vendor: u32,
            product: u32,
            version: u32,
            usage_page: u16,
            usage: u16,
            /// The mouse and keyboard variants of this structure are longer.
            rest: [u32; 2],
        }

        #[link(name = "user32")]
        extern "system" {
            fn CreateWindowExW(
                ex_style: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize,
                instance: isize, param: *const c_void,
            ) -> isize;
            fn RegisterRawInputDevices(devices: *const RawInputDevice, count: u32, size: u32) -> i32;
            fn GetRawInputData(input: isize, command: u32, data: *mut c_void, size: *mut u32, header: u32) -> u32;
            fn GetRawInputDeviceInfoW(device: isize, command: u32, data: *mut c_void, size: *mut u32) -> u32;
            fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
            fn DispatchMessageW(msg: *const Msg) -> isize;
        }

        fn info(device: isize) -> Option<DeviceInfo> {
            let mut size = std::mem::size_of::<DeviceInfo>() as u32;
            let mut info = DeviceInfo { size, ..Default::default() };
            let n = unsafe { GetRawInputDeviceInfoW(device, RIDI_DEVICEINFO, &mut info as *mut DeviceInfo as *mut c_void, &mut size) };
            (n != u32::MAX && n != 0 && info.kind == RIM_TYPEHID).then_some(info)
        }

        /// The id and held buttons of every PlayStation controller.
        pub fn held() -> Vec<(u32, u16)> {
            let pads = PADS.lock().unwrap();
            pads.iter().filter_map(|(device, pad)| pad.as_ref().map(|p| (RAW | *device as u32, p.buttons))).collect()
        }

        fn read(input: isize, buffer: &mut Vec<u64>) {
            let head = std::mem::size_of::<Header>();
            let mut size = 0u32;
            unsafe {
                if GetRawInputData(input, RID_INPUT, std::ptr::null_mut(), &mut size, head as u32) != 0 || (size as usize) < head + 8 {
                    return;
                }
                buffer.resize((size as usize).div_ceil(8), 0);
                if GetRawInputData(input, RID_INPUT, buffer.as_mut_ptr() as *mut c_void, &mut size, head as u32) != size {
                    return;
                }
            }
            let bytes = unsafe { std::slice::from_raw_parts(buffer.as_ptr() as *const u8, size as usize) };
            let header = unsafe { *(buffer.as_ptr() as *const Header) };
            if header.kind != RIM_TYPEHID {
                return;
            }
            let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
            let (len, count) = (word(head), word(head + 4));
            let reports = &bytes[head + 8..];
            let mut pads = PADS.lock().unwrap();
            let pad = pads.entry(header.device).or_insert_with(|| {
                info(header.device).filter(|i| i.vendor == SONY as u32).map(|i| Pad { pid: i.product as u16, buttons: 0 })
            });
            if let (Some(pad), true) = (pad, len > 0) {
                for report in reports.chunks_exact(len).take(count) {
                    if let Some(b) = buttons(SONY, pad.pid, report) {
                        pad.buttons = b;
                    }
                }
            }
        }

        pub fn listen() {
            let class: Vec<u16> = "Static\0".encode_utf16().collect();
            unsafe {
                let hwnd = CreateWindowExW(0, class.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, 0, 0, std::ptr::null());
                if hwnd == 0 {
                    return;
                }
                let device = |usage| RawInputDevice { usage_page: GENERIC_DESKTOP, usage, flags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY, target: hwnd };
                let devices = [device(JOYSTICK), device(GAMEPAD)];
                if RegisterRawInputDevices(devices.as_ptr(), 2, std::mem::size_of::<RawInputDevice>() as u32) == 0 {
                    return;
                }
                let mut buffer = Vec::new();
                let mut msg: Msg = std::mem::zeroed();
                while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                    if msg.message == WM_INPUT {
                        read(msg.lparam, &mut buffer);
                    } else if msg.message == WM_INPUT_DEVICE_CHANGE && msg.wparam == GIDC_REMOVAL {
                        PADS.lock().unwrap().remove(&msg.lparam);
                    }
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{Area, Capture};

    pub fn game_screen() -> Option<(Option<Area>, Option<Capture>)> {
        None
    }
    pub fn wait_for_release(_limit: std::time::Duration) {}
    pub fn exclude_from_capture(_w: &tauri::WebviewWindow) {}
    pub fn restore_foreground() {}
    pub fn reload_hotkey() {}
    pub fn listen(_app: tauri::AppHandle) {}
}
