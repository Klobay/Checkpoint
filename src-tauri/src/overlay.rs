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
    pub pause: bool,
}

static CONFIG: Mutex<Config> = Mutex::new(Config { enabled: true, shortcut: None, pad: None, pause: false });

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
        pause: settings.overlay_pause,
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
    if config().pause {
        platform::pause_foreground();
    }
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

pub fn release() {
    platform::resume_paused();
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
    if app.get_webview_window(LABEL).is_none() || !VISIBLE.swap(false, Ordering::SeqCst) {
        return;
    }
    HIDING.store(true, Ordering::SeqCst);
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
    platform::resume_paused();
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

    use tauri::AppHandle;

    use super::{Area, Capture, Frame};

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
    static PAUSED: AtomicIsize = AtomicIsize::new(0);
    const SW_RESTORE: i32 = 9;
    const PROCESS_SUSPEND_RESUME: u32 = 0x0800;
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
        fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        fn ReleaseDC(hwnd: isize, dc: isize) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThreadId() -> u32;
        fn GetCurrentProcessId() -> u32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn CloseHandle(handle: isize) -> i32;
    }

    #[link(name = "ntdll")]
    extern "system" {
        fn NtSuspendProcess(process: isize) -> i32;
        fn NtResumeProcess(process: isize) -> i32;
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
        pad || RELEASE_KEYS.iter().any(|&vk| unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000 != 0)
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

    pub fn pause_foreground() {
        let hwnd = FOREGROUND.load(Ordering::SeqCst);
        if hwnd == 0 || PAUSED.load(Ordering::SeqCst) != 0 || SHELL_CLASSES.contains(&class_name(hwnd).as_str()) {
            return;
        }
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 || pid == GetCurrentProcessId() {
                return;
            }
            let process = OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid);
            if process == 0 {
                return;
            }
            if NtSuspendProcess(process) >= 0 {
                PAUSED.store(process, Ordering::SeqCst);
            } else {
                CloseHandle(process);
            }
        }
    }

    pub fn resume_paused() {
        let process = PAUSED.swap(0, Ordering::SeqCst);
        if process != 0 {
            unsafe {
                NtResumeProcess(process);
                CloseHandle(process);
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
    use super::{Area, Capture};

    pub fn game_screen() -> Option<(Option<Area>, Option<Capture>)> {
        None
    }
    pub fn pause_foreground() {}
    pub fn resume_paused() {}
    pub fn wait_for_release(_limit: std::time::Duration) {}
    pub fn exclude_from_capture(_w: &tauri::WebviewWindow) {}
    pub fn restore_foreground() {}
    pub fn reload_hotkey() {}
    pub fn listen(_app: tauri::AppHandle) {}
}
