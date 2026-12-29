//! Seeing the screen, and acting on it with the mouse and keyboard.

mod elements;

use std::{
    ptr::null_mut,
    sync::{
        atomic::{AtomicU32, Ordering},
        Mutex,
    },
    thread,
    time::Duration,
};

pub use elements::{in_search_box, press as press_labelled, press_at, select_tab, select_tab_at, tabs};

use crate::{lang, pick};
use base64::Engine;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM, RECT},
    Graphics::{
        Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
        Gdi::*,
    },
    System::SystemInformation::GetTickCount,
    System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const WIDTH: i32 = 1280;

/// How long the owner's mouse and keyboard must be still before Power uses them, and how long it waits for that.
const STILL: u32 = 1000;
const WAIT: Duration = Duration::from_secs(5);
/// When Power itself last sent input: Windows counts that as input too.
static OURS: AtomicU32 = AtomicU32::new(0);

/// Wait while the owner is using the mouse or keyboard, so that Power does not fight them for it.
pub fn hands_off() -> Result<(), String> {
    let started = std::time::Instant::now();
    loop {
        let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let now = unsafe { GetTickCount() };
        if unsafe { GetLastInputInfo(&mut last) } == 0 || free(now, last.dwTime, OURS.load(Ordering::Relaxed)) {
            return Ok(());
        }
        if started.elapsed() > WAIT {
            return Err(lang::pick(
                "you are using the mouse or keyboard, so I left them alone",
                "Tuan sedang memakai mouse atau keyboard, jadi tidak saya sentuh.",
            )
            .into());
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// The last input was Power's own, or long enough ago.
fn free(now: u32, last: u32, ours: u32) -> bool {
    last.wrapping_sub(ours) < 50 || ours.wrapping_sub(last) < 50 || now.wrapping_sub(last) >= STILL
}

/// Call after sending input.
pub fn ours() {
    OURS.store(unsafe { GetTickCount() }, Ordering::Relaxed);
}

/// The monitor in the last picture, as left, top, width and height: a point the model finds on it is on that monitor.
static VIEW: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);

/// The monitor with the window in front, which is the one the owner is looking at; else the primary one.
fn view() -> (i32, i32, i32, i32) {
    unsafe {
        let window = GetForegroundWindow();
        let monitor = MonitorFromWindow(if is_desktop(window) { null_mut() } else { window }, MONITOR_DEFAULTTOPRIMARY);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return (0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        }
        let area = info.rcMonitor;
        (area.left, area.top, area.right - area.left, area.bottom - area.top)
    }
}

/// The desktop and the taskbar are windows, too, but not ones the owner opened.
fn is_desktop(window: HWND) -> bool {
    let mut class = [0u16; 32];
    let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) }.max(0) as usize;
    window.is_null() || ["Progman", "WorkerW", "Shell_TrayWnd"].contains(&String::from_utf16_lossy(&class[..length]).as_str())
}

/// The monitor with the window in front as a PNG data URL, shrunk to 1280 wide.
pub fn capture() -> Result<String, String> {
    unsafe {
        let (left, top, full_w, full_h) = view();
        if full_w <= 0 || full_h <= 0 {
            return Err("there is no screen".into());
        }
        let (width, height) = (WIDTH.min(full_w), (full_h * WIDTH.min(full_w)) / full_w);
        let screen = GetDC(null_mut());
        let memory = CreateCompatibleDC(screen);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(memory, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut pixels = Vec::new();
        if !bitmap.is_null() {
            let old = SelectObject(memory, bitmap);
            SetStretchBltMode(memory, HALFTONE);
            if StretchBlt(memory, 0, 0, width, height, screen, left, top, full_w, full_h, SRCCOPY) != 0 {
                let bgra = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize);
                pixels = bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0]]).collect();
            }
            SelectObject(memory, old);
            DeleteObject(bitmap);
        }
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
        if pixels.is_empty() {
            return Err(lang::pick(
                "the screen could not be captured; is it locked?",
                "Layarnya tidak bisa saya lihat, Tuan. Mungkin terkunci.",
            )
            .into());
        }
        *VIEW.lock().unwrap() = Some((left, top, full_w, full_h));
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_compression(png::Compression::Fast);
        encoder.write_header().and_then(|mut w| w.write_image_data(&pixels)).map_err(|e| e.to_string())?;
        Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(file)))
    }
}

/// Titles of the windows that are open and not minimised, the front one first.
pub fn windows() -> Vec<String> {
    open_windows().into_iter().filter(|w| !w.2).map(|w| w.1).collect()
}

/// The titles of all open windows, minimised ones as well.
pub fn open_titles() -> Vec<String> {
    open_windows().into_iter().map(|w| w.1).collect()
}

/// The last part of a title names the app: "Inbox - Gmail - Google Chrome". A name may have a hyphen of its own.
pub fn app_of(title: &str) -> String {
    let title = title.replace(" \u{2013} ", " - ").replace(" \u{2014} ", " - ").replace(" | ", " - ");
    title.rsplit(" - ").next().unwrap_or(&title).trim().to_string()
}

/// Each window with its title, and whether it is minimised.
fn open_windows() -> Vec<(HWND, String, bool)> {
    unsafe extern "system" fn add(hwnd: HWND, windows: LPARAM) -> i32 {
        unsafe {
            let (mut cloaked, mut process, mut area) = (0u32, 0u32, std::mem::zeroed::<RECT>());
            DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, &mut cloaked as *mut u32 as _, 4);
            GetWindowThreadProcessId(hwnd, &mut process);
            GetWindowRect(hwnd, &mut area);
            let minimised = IsIconic(hwnd) != 0;
            let small = !minimised && (area.right - area.left < 100 || area.bottom - area.top < 60);
            let mut class = [0u16; 16];
            let length = GetClassNameW(hwnd, class.as_mut_ptr(), 16).max(0) as usize;
            let desktop = String::from_utf16_lossy(&class[..length]) == "Progman";
            if IsWindowVisible(hwnd) != 0 && cloaked == 0 && !small && !desktop && process != std::process::id() {
                let mut title = [0u16; 128];
                let length = GetWindowTextW(hwnd, title.as_mut_ptr(), 128).max(0) as usize;
                if length > 0 {
                    (*(windows as *mut Vec<(HWND, String, bool)>)).push((hwnd, String::from_utf16_lossy(&title[..length]), minimised));
                }
            }
        }
        1
    }
    let mut windows = Vec::new();
    unsafe { EnumWindows(Some(add), &mut windows as *mut Vec<(HWND, String, bool)> as LPARAM) };
    windows
}

/// Left click at a point on the 0-1000 grid the model answers in.
pub fn click(x: f64, y: f64) -> Result<(), String> {
    let (px, py) = pixel(x, y)?;
    press_at(px, py)
}

/// A point on the 0-1000 grid as screen pixels.
fn pixel(x: f64, y: f64) -> Result<(i32, i32), String> {
    if !(0.0..=1000.0).contains(&x) || !(0.0..=1000.0).contains(&y) {
        return Err("that point is off the screen".into());
    }
    Ok(on(VIEW.lock().unwrap().unwrap_or_else(view), x, y))
}

fn on((left, top, width, height): (i32, i32, i32, i32), x: f64, y: f64) -> (i32, i32) {
    let along = |part: f64, size: i32| (part / 1000.0 * (size - 1) as f64).round() as i32;
    (left + along(x, width), top + along(y, height))
}

/// Two left clicks, which is what opens a desktop icon or a file. Always the mouse: a control's own "invoke" only selects those.
pub fn double_click(x: f64, y: f64) -> Result<(), String> {
    let (px, py) = pixel(x, y)?;
    crate::widget::pointer(px, py);
    click_at(px, py)?;
    click_at(px, py)
}

/// Left click at a pixel.
pub fn click_at(px: i32, py: i32) -> Result<(), String> {
    hands_off()?;
    unsafe {
        if SetCursorPos(px, py) == 0 {
            return Err("the mouse could not be moved".into());
        }
        send(&[mouse(MOUSEEVENTF_LEFTDOWN), mouse(MOUSEEVENTF_LEFTUP)])
    }
}

fn mouse(flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    }
}

fn key(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    }
}

fn send(inputs: &[INPUT]) -> Result<(), String> {
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) };
    ours();
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err(lang::pick(
            "Windows refused the input; the window in front may be running as administrator",
            "Windows menolaknya, Tuan. Mungkin jendela di depan berjalan sebagai administrator.",
        )
        .into())
    }
}

/// Type into whatever has the focus. Line breaks become spaces: typing never presses Enter.
pub fn type_text(text: &str) -> Result<(), String> {
    let inputs: Vec<INPUT> = text
        .replace(['\r', '\n', '\t'], " ")
        .encode_utf16()
        .flat_map(|c| [key(0, c, KEYEVENTF_UNICODE), key(0, c, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)])
        .collect();
    hands_off()?;
    send(&inputs)
}

/// One named key or shortcut from a fixed list.
pub fn press(name: &str) -> Result<(), String> {
    let keys: &[u16] = match name {
        "enter" => &[VK_RETURN],
        "escape" => &[VK_ESCAPE],
        "tab" => &[VK_TAB],
        "space" => &[VK_SPACE],
        "backspace" => &[VK_BACK],
        "back" => &[VK_MENU, VK_LEFT],
        "next_tab" => &[VK_CONTROL, VK_TAB],
        "previous_tab" => &[VK_CONTROL, VK_SHIFT, VK_TAB],
        "close_tab" => &[VK_CONTROL, b'W' as u16],
        "reopen_tab" => &[VK_CONTROL, VK_SHIFT, b'T' as u16],
        "zoom_in" => &[VK_CONTROL, VK_OEM_PLUS],
        "zoom_out" => &[VK_CONTROL, VK_OEM_MINUS],
        "zoom_reset" => &[VK_CONTROL, b'0' as u16],
        "new_tab" => &[VK_CONTROL, b'T' as u16],
        "address_bar" => &[VK_CONTROL, b'L' as u16],
        "select_all" => &[VK_CONTROL, b'A' as u16],
        "copy" => &[VK_CONTROL, b'C' as u16],
        "paste" => &[VK_CONTROL, b'V' as u16],
        "refresh" => &[VK_F5],
        "fullscreen" => &[b'F' as u16],
        _ => return Err(format!("unknown key {name}")),
    };
    let down = keys.iter().map(|&k| key(k, 0, 0));
    let up = keys.iter().rev().map(|&k| key(k, 0, KEYEVENTF_KEYUP));
    let inputs: Vec<INPUT> = down.chain(up).collect();
    hands_off()?;
    send(&inputs)
}

/// Typing into a terminal runs code, so it has to be asked first.
// shortcut: a terminal built into another app (an editor) is not recognised.
pub fn terminal_in_front() -> bool {
    is_terminal(unsafe { GetForegroundWindow() })
}

fn is_terminal(window: HWND) -> bool {
    let mut class = [0u16; 64];
    let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) };
    let class = String::from_utf16_lossy(&class[..length.max(0) as usize]);
    ["ConsoleWindowClass", "CASCADIA_HOSTING_WINDOW_CLASS", "mintty", "PseudoConsoleWindow"].contains(&class.as_str())
}

/// Ask every window of the app called `name` to close, as its own close button does: it can still ask about unsaved
/// work. Windows that run commands are left alone, since closing one ends what runs in it.
pub fn close_app(name: &str) -> Result<String, String> {
    let (mut closed, mut kept) = (0, false);
    for (window, title, program) in windows_of(name) {
        if runs_commands(&title, &program) {
            kept = true;
        } else if unsafe { PostMessageW(window, WM_CLOSE, 0, 0) } != 0 {
            closed += 1;
        }
    }
    match (closed, kept) {
        (0, true) => {
            Err(lang::pick("that one runs commands, so I will not close it", "Yang itu menjalankan perintah, Tuan, jadi tidak saya tutup.")
                .into())
        }
        (0, false) if lang::indonesian() => Err(format!("Tidak ada jendela {name} yang terbuka, Tuan.")),
        (0, false) => Err(format!("no window of {name} is open")),
        _ => Ok(format!("Closed {name}.")),
    }
}

/// The windows that go when only `keep` stays ("" for the one in front), with their apps' names.
fn all_but(keep: &[String]) -> Result<Vec<(HWND, String)>, String> {
    let mut kept = Vec::new();
    for name in keep {
        let windows = if name.is_empty() { vec![(window_of("")?, front().0, front().1)] } else { windows_of(name) };
        if windows.is_empty() {
            return Err(pick!(
                "{name} is not open, sir, so I closed nothing.",
                "{name} tidak sedang terbuka, Tuan, jadi tidak ada yang saya tutup."
            ));
        }
        kept.extend(windows);
    }
    let mut closing: Vec<(HWND, String)> = Vec::new();
    for (window, title, _) in open_windows() {
        let program = describe(window).1;
        // A dialog goes with its window, and a tool window, such as an overlay, is not one the owner opened.
        let own = unsafe { GetWindow(window, GW_OWNER).is_null() && GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0 };
        if own && !is_terminal(window) && !runs_commands(&title, &program) && !stays(window, &program, &kept) {
            closing.push((window, app_of(&title)));
        }
    }
    Ok(closing)
}

/// Ask every app but those in `keep` ("" for the one in front) to close, after a yes that names them. Nothing is closed when
/// one of `keep` is not open: it may have been misheard. Terminals and Claude stay open, as in `close_app`.
pub fn close_all_but(keep: &[String], confirm: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
    let closing = all_but(keep)?;
    let mut names: Vec<&str> = closing.iter().map(|(_, name)| name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    let names = names.join(", ");
    if names.is_empty() {
        return Err(lang::pick("There is nothing else to close, sir.", "Tidak ada yang lain untuk ditutup, Tuan.").into());
    }
    if !confirm(&pick!("This closes {names}. Should I?", "Yang akan ditutup: {names}. Boleh?")) {
        return Err(crate::tools::refused());
    }
    let mut refused = Vec::new();
    for (window, name) in closing {
        if unsafe { PostMessageW(window, WM_CLOSE, 0, 0) } == 0 {
            refused.push(name);
        }
    }
    match (refused.join(", "), lang::indonesian()) {
        (none, _) if none.is_empty() => Ok(format!("Asked to close: {names}.")),
        (left, true) => Err(format!("Windows tidak mengizinkan saya menutup {left}, Tuan.")),
        (left, false) => Err(format!("Windows does not let me close {left}, sir.")),
    }
}

/// One of the windows to keep, or another of the same program. Store apps share one program, so there only the window counts.
fn stays(window: HWND, program: &str, kept: &[(HWND, String, String)]) -> bool {
    let shared = program.is_empty() || program.to_lowercase().ends_with("applicationframehost.exe");
    kept.iter().any(|(one, _, its)| *one == window || !shared && its == program)
}

/// Windows' own picture of the whole screen, which it keeps in Pictures\Screenshots.
pub fn take_picture() -> Result<String, String> {
    with_windows_key(VK_SNAPSHOT)?;
    Ok(lang::pick(
        "The picture is in your Screenshots folder, under Pictures, sir.",
        "Gambarnya ada di folder Screenshots, di dalam Pictures, Tuan.",
    )
    .into())
}

fn with_windows_key(other: u16) -> Result<(), String> {
    hands_off()?;
    // Both sides of the keyboard have this key; without the flag Windows takes it for the one on the number pad.
    let extended = if other == VK_SNAPSHOT { KEYEVENTF_EXTENDEDKEY } else { 0 };
    let up = KEYEVENTF_KEYUP;
    send(&[key(VK_LWIN, 0, 0), key(other, 0, extended), key(other, 0, extended | up), key(VK_LWIN, 0, up)])
}

/// The window in front, or the one of the app called `name`; the one used last when it has several.
fn window_of(name: &str) -> Result<HWND, String> {
    if name.is_empty() {
        let window = unsafe { GetForegroundWindow() };
        return match is_desktop(window) {
            true => Err(lang::pick("there is no window in front", "Tidak ada jendela di depan, Tuan.").into()),
            false => Ok(window),
        };
    }
    // Windows lists them front to back.
    windows_of(name)
        .into_iter()
        .next()
        .map(|(window, ..)| window)
        .ok_or_else(|| pick!("no window of {name} is open", "Tidak ada jendela {name} yang terbuka, Tuan."))
}

fn about(monitor: HMONITOR) -> MONITORINFO {
    unsafe {
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(monitor, &mut info);
        info
    }
}

/// Put a window on the first monitor, which is the primary one, on the second, or on the next.
fn to_monitor(window: HWND, which: &str) -> Result<String, String> {
    unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, monitors: LPARAM) -> i32 {
        unsafe { (*(monitors as *mut Vec<HMONITOR>)).push(monitor) };
        1
    }
    let mut monitors: Vec<HMONITOR> = Vec::new();
    unsafe { EnumDisplayMonitors(null_mut(), std::ptr::null(), Some(add), &mut monitors as *mut Vec<HMONITOR> as LPARAM) };
    if monitors.len() < 2 {
        return Err(lang::pick("There is only one monitor, sir.", "Monitornya hanya satu, Tuan.").into());
    }
    monitors.sort_by_key(|&monitor| {
        let info = about(monitor);
        (info.dwFlags & MONITORINFOF_PRIMARY == 0, info.rcMonitor.left, info.rcMonitor.top)
    });
    unsafe {
        let now = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        let to = match which {
            "first_monitor" => monitors[0],
            "second_monitor" => monitors[1],
            _ => monitors[(monitors.iter().position(|&monitor| monitor == now).unwrap_or(0) + 1) % monitors.len()],
        };
        if to == now {
            return Ok("Done.".into());
        }
        let large = IsZoomed(window) != 0;
        ShowWindow(window, SW_RESTORE);
        let mut area: RECT = std::mem::zeroed();
        GetWindowRect(window, &mut area);
        let (x, y, width, height) = moved(area, about(now).rcWork, about(to).rcWork);
        // Twice: on a monitor with another scale, the window changes its own size after the first.
        for _ in 0..2 {
            if SetWindowPos(window, null_mut(), x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE) == 0 {
                return Err(cannot_move());
            }
        }
        if large {
            ShowWindow(window, SW_MAXIMIZE);
        }
    }
    Ok("Done.".into())
}

/// Left, top, width and height of a window at the same place on another monitor, no larger than there is room for.
fn moved(window: RECT, from: RECT, to: RECT) -> (i32, i32, i32, i32) {
    let along = |start: i32, end: i32, from: i32, to: i32, room: i32| {
        let size = (end - start).min(room);
        (to + (start - from).clamp(0, room - size), size)
    };
    let (x, width) = along(window.left, window.right, from.left, to.left, to.right - to.left);
    let (y, height) = along(window.top, window.bottom, from.top, to.top, to.bottom - to.top);
    (x, y, width, height)
}

fn cannot_move() -> String {
    lang::pick("Windows does not let me move that window", "Windows tidak mengizinkan jendela itu dipindah, Tuan.").into()
}

/// Put a window on one half of its monitor. Not with the Windows key and an arrow: what that does depends on where
/// the window was.
fn half(window: HWND, right: bool) -> Result<String, String> {
    unsafe {
        ShowWindow(window, SW_RESTORE);
        let info = about(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST));
        let (room, mut whole, mut seen): (RECT, RECT, RECT) = (info.rcWork, std::mem::zeroed(), std::mem::zeroed());
        // A window is a few pixels larger than it looks; left out, there would be a gap around it.
        GetWindowRect(window, &mut whole);
        if DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut seen as *mut _ as _, size_of::<RECT>() as u32) != 0 {
            seen = whole;
        }
        let middle = (room.left + room.right) / 2;
        let (from, to) = if right { (middle, room.right) } else { (room.left, middle) };
        let (x, y) = (from - (seen.left - whole.left), room.top - (seen.top - whole.top));
        let (width, height) = (to + (whole.right - seen.right) - x, room.bottom + (whole.bottom - seen.bottom) - y);
        if SetWindowPos(window, null_mut(), x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE) == 0 {
            return Err(cannot_move());
        }
    }
    Ok("Done.".into())
}

/// Make the window in front, or that of `app`, small or large, put it on one half of the screen or on another
/// monitor, or show the desktop.
pub fn arrange(how: &str, app: &str) -> Result<String, String> {
    let how = match how {
        "desktop" => {
            return with_windows_key(b'D' as u16).map(|()| "The desktop is shown.".into());
        }
        "left" | "right" => return half(window_of(app)?, how == "right"),
        "first_monitor" | "second_monitor" | "other_monitor" => return to_monitor(window_of(app)?, how),
        "minimize" => SW_MINIMIZE,
        "maximize" => SW_MAXIMIZE,
        "restore" => SW_RESTORE,
        _ => return Err(format!("unknown arrangement {how}")),
    };
    unsafe { ShowWindow(window_of(app)?, how) };
    Ok("Done.".into())
}

/// Bring a window of the app called `name` to the front, the one used last when it has several.
pub fn switch_to(name: &str) -> Result<String, String> {
    let window = window_of(name)?;
    hands_off()?;
    unsafe {
        if IsIconic(window) != 0 {
            ShowWindow(window, SW_RESTORE);
        }
        // Windows lets a program change the window in front only right after input of its own: here, a mouse that does not move.
        send(&[mouse(0)])?;
        SetForegroundWindow(window);
        std::thread::sleep(std::time::Duration::from_millis(100));
        if GetForegroundWindow() == window {
            return Ok(format!("{name} is in front."));
        }
    }
    Err(lang::pick("Windows kept another window in front", "Windows tetap menahan jendela lain di depan, Tuan.").into())
}

/// Whether the app called `name` has a window, so that "close" can only mean that.
pub fn is_open(name: &str) -> bool {
    !windows_of(name).is_empty()
}

/// Whether the program at this path is the app called `name`: by its file name, or by a window of that app.
pub fn runs_as(name: &str, programs: &[String]) -> Vec<bool> {
    let windows = windows_of(name);
    let same = |program: &String| is_app(name, "-", program) || !program.is_empty() && windows.iter().any(|w| w.2 == *program);
    programs.iter().map(same).collect()
}

/// The windows of the app called `name`, with their titles and programs.
fn windows_of(name: &str) -> Vec<(HWND, String, String)> {
    unsafe extern "system" fn add(hwnd: HWND, windows: LPARAM) -> i32 {
        unsafe {
            if IsWindowVisible(hwnd) != 0 && !GetWindow(hwnd, GW_OWNER).is_null() {
                return 1;
            }
            if IsWindowVisible(hwnd) != 0 {
                (*(windows as *mut Vec<HWND>)).push(hwnd);
            }
        }
        1
    }
    let mut windows: Vec<HWND> = Vec::new();
    unsafe { EnumWindows(Some(add), &mut windows as *mut Vec<HWND> as LPARAM) };
    let described = windows.into_iter().map(|window| (window, describe(window)));
    described
        .filter(|(_, (title, program))| is_app(name, title, program))
        .map(|(window, (title, program))| (window, title, program))
        .collect()
}

/// Is this window of the app the owner names? By the program's file name, or the app's name at the end of the title.
fn is_app(name: &str, title: &str, program: &str) -> bool {
    // Word's windows say "Word", Edge's say "Microsoft Edge".
    let plain =
        |name: &str| name.trim().to_lowercase().replace('\u{200b}', "").replace("microsoft ", "").replace("kalkulator", "calculator");
    let name = plain(name);
    let file = program.rsplit('\\').next().unwrap_or_default().to_lowercase();
    let file = file.trim_end_matches(".exe");
    // Edge writes its name with an invisible space.
    let title = plain(title);
    // The desktop and the taskbar are explorer.exe too; only its folder windows are an "app".
    if name.is_empty() || file.is_empty() || matches!(title.as_str(), "" | "program manager") || file == "power" {
        return false;
    }
    if matches!(name.as_str(), "explorer" | "file explorer") {
        return file == "explorer";
    }
    name.split_whitespace().any(|w| w == file)
        || title == name
        || title.rsplit([' ', '-', '\u{2014}']).next() == Some(name.as_str())
        || title.ends_with(&format!("- {name}"))
}

/// Claude (the app or a tab) or a terminal workspace: what is sent there may be run on this PC.
pub fn agent_in_front() -> bool {
    let (title, program) = front();
    runs_commands(&title, &program)
}

/// The title and program path of the window in front.
pub fn front() -> (String, String) {
    describe(unsafe { GetForegroundWindow() })
}

fn describe(window: HWND) -> (String, String) {
    let mut title = [0u16; 256];
    unsafe {
        let length = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
        let mut id = 0;
        GetWindowThreadProcessId(window, &mut id);
        (String::from_utf16_lossy(&title[..length.max(0) as usize]), program_of(id))
    }
}

/// The path of the program a process runs; empty when Windows does not tell.
pub fn program_of(id: u32) -> String {
    let mut path = [0u16; 512];
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        let mut size = path.len() as u32;
        if process.is_null() || QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut size) == 0 {
            size = 0;
        }
        if !process.is_null() {
            CloseHandle(process);
        }
        String::from_utf16_lossy(&path[..size as usize])
    }
}

fn runs_commands(title: &str, program: &str) -> bool {
    let name = program.rsplit('\\').next().unwrap_or_default().to_lowercase();
    title.to_lowercase().contains("claude")
        || matches!(name.as_str(), "tern.exe" | "claude.exe" | "windowsterminal.exe" | "wezterm-gui.exe" | "alacritty.exe" | "warp.exe")
}

/// Clicking these may send, delete or spend something.
pub fn is_risky(target: &str) -> bool {
    target.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|w| {
        matches!(
            w,
            "send"
                | "delete"
                | "remove"
                | "buy"
                | "pay"
                | "purchase"
                | "order"
                | "submit"
                | "post"
                | "publish"
                | "confirm"
                | "transfer"
                | "install"
                | "uninstall"
                | "run"
                | "kirim"
                | "kirimkan"
                | "hapus"
                | "buang"
                | "beli"
                | "bayar"
                | "pesan"
                | "posting"
                | "terbitkan"
                | "konfirmasi"
                | "setuju"
                | "pasang"
                | "instal"
                | "copot"
                | "jalankan"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "takes a picture of the screen"]
    fn the_monitor_in_front_is_captured() {
        assert!(super::capture().unwrap().len() > 10_000);
        let (_, _, width, height) = super::VIEW.lock().unwrap().unwrap();
        assert!(width > 0 && height > 0 && super::pixel(500.0, 500.0).is_ok());
    }

    #[test]
    fn a_point_is_on_the_monitor_in_the_picture() {
        assert_eq!(super::on((0, 0, 1920, 1080), 1000.0, 1000.0), (1919, 1079));
        // One to the left of the primary monitor, and higher up.
        assert_eq!(super::on((-2560, -300, 2560, 1440), 0.0, 0.0), (-2560, -300));
        assert_eq!(super::on((-2560, -300, 2560, 1440), 1000.0, 1000.0), (-1, 1139));
    }

    #[test]
    fn places_that_run_what_is_sent() {
        assert!(runs_commands("Default", r"C:\Apps\Tern\tern.exe"));
        assert!(runs_commands("Claude", r"C:\x\chrome.exe"));
        assert!(!runs_commands("YouTube", r"C:\x\chrome.exe"));
    }

    #[test]
    fn power_waits_for_the_owner_but_not_for_itself() {
        assert!(!free(10_000, 9_900, 5_000)); // the owner moved just now
        assert!(free(10_000, 9_900, 9_895)); // that was Power
        assert!(free(10_000, 8_000, 5_000)); // still for two seconds
    }

    #[test]
    fn an_app_is_known_by_its_program_or_title() {
        let chrome = r"C:\x\chrome.exe";
        assert!(
            is_app("Microsoft Edge", "Cars - Microsoft\u{200b} Edge", r"C:\x\msedge.exe")
                && is_app("Brave", "Cars - Brave", r"C:\x\brave.exe")
        );
        assert!(is_app("Google Chrome", "Cars - YouTube - Google Chrome", chrome) && is_app("chrome", "New Tab", chrome));
        let word = r"C:\x\WINWORD.EXE";
        assert!(
            is_app("Microsoft Word", "Word", word)
                && is_app("Microsoft Word", "Document1 - Word", word)
                && is_app("word", "Skripsi - Word", word)
        );
        assert!(is_app("kalkulator", "Calculator", r"C:\x\ApplicationFrameHost.exe"));
        assert!(!is_app("Microsoft Word", "Book1 - Excel", r"C:\x\EXCEL.EXE") && !is_app("window", "Word", word));
        assert!(is_app("notepad", "Untitled - Notepad", r"C:\Windows\notepad.exe"));
        assert!(is_app("Calculator", "Calculator", r"C:\Windows\ApplicationFrameHost.exe"));
        assert!(!is_app("chrome", "Chrome tips - Notepad", r"C:\Windows\notepad.exe"));
        assert!(!is_app("explorer", "Program Manager", r"C:\Windows\explorer.exe"));
        assert!(!is_app("", "x", chrome) && !is_app("power", "Power", r"C:\x\power.exe"));
    }

    #[test]
    fn what_was_to_be_kept_stays_open() {
        let (one, two, three) = (1 as HWND, 2 as HWND, 3 as HWND);
        let (word, host) = (r"C:\x\WINWORD.EXE", r"C:\Windows\System32\ApplicationFrameHost.exe");
        let kept = [(one, "Skripsi - Word".into(), word.into()), (two, "Calculator".into(), host.into())];
        assert!(stays(one, word, &kept) && stays(three, word, &kept) && stays(two, host, &kept));
        assert!(!stays(three, host, &kept) && !stays(three, "", &kept) && !stays(three, r"C:\x\chrome.exe", &kept));
        // Misheard: nothing is asked and nothing is closed.
        assert!(close_all_but(&["no such application".into()], &mut |_| panic!("asked")).is_err());
    }

    #[test]
    #[ignore = "reads what is open on this PC; closes nothing"]
    fn what_would_be_closed_is_asked_first() {
        let mut asked = String::new();
        let told = close_all_but(&[], &mut |question| {
            asked = question.into();
            false
        });
        println!("{asked}\n{told:?}");
        assert!(told.is_err());
    }

    #[test]
    #[ignore = "opens the Character Map and closes it again, and nothing else"]
    fn what_was_agreed_to_is_closed() {
        let app = "Character Map";
        assert!(!is_open(app), "close it first");
        let mut started = std::process::Command::new("charmap").spawn().unwrap();
        let wait = |open: bool| {
            (0..50).any(|_| {
                is_open(app) == open || {
                    thread::sleep(Duration::from_millis(100));
                    false
                }
            })
        };
        assert!(wait(true));
        println!("other monitor: {:?}", arrange("other_monitor", app));
        let keep: Vec<String> = open_titles().iter().map(|title| app_of(title)).filter(|name| name != app && is_open(name)).collect();
        let mut asked = String::new();
        let told = close_all_but(&keep, &mut |question| {
            asked = question.into();
            // Yes only when it is the one thing that would close.
            [format!("This closes {app}. Should I?"), format!("Yang akan ditutup: {app}. Boleh?")].contains(&asked)
        });
        println!("{asked}\n{told:?}");
        let closed = wait(false);
        let _ = close_app(app);
        assert!(told.is_ok() && closed);
        started.wait().unwrap();
    }

    #[test]
    fn a_window_keeps_its_place_on_another_monitor() {
        let area = |left, top, right, bottom| RECT { left, top, right, bottom };
        let (here, there) = (area(0, 0, 1920, 1040), area(-1280, 100, 0, 820));
        assert_eq!(moved(area(100, 50, 900, 650), here, there), (-1180, 150, 800, 600));
        // Too far to the right, and too large.
        assert_eq!(moved(area(1100, 50, 1900, 650), here, there), (-800, 150, 800, 600));
        assert_eq!(moved(area(-8, -8, 1928, 1048), here, there), (-1280, 100, 1280, 720));
    }

    #[test]
    fn sending_and_deleting_are_risky() {
        assert!(is_risky("the Send button"));
        assert!(is_risky("Delete."));
        assert!(is_risky("tombol Kirim"));
        assert!(!is_risky("the second video"));
        assert!(!is_risky("the runner video"));
    }
}
