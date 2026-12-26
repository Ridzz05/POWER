//! The floating character: a transparent always-on-top window with no buttons.

use std::{
    ptr::{null, null_mut},
    sync::atomic::{AtomicU64, AtomicU8, Ordering},
    thread,
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
    Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
        BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

use crate::orb;

#[derive(Clone, Copy)]
pub enum State {
    Idle,
    Listening,
    Thinking,
    Speaking,
}

static STATE: AtomicU8 = AtomicU8::new(0);
static LISTEN_UNTIL: AtomicU64 = AtomicU64::new(0);

fn millis() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Returns the state it replaced.
pub fn set(state: State) -> State {
    match STATE.swap(state as u8, Ordering::Relaxed) {
        1 => State::Listening,
        2 => State::Thinking,
        3 => State::Speaking,
        _ => State::Idle,
    }
}

/// Show "listening" instead of "idle" while follow-ups need no wake phrase.
pub fn listen_for(duration: Duration) {
    LISTEN_UNTIL.store(millis() + duration.as_millis() as u64, Ordering::Relaxed);
}

fn shown() -> usize {
    match STATE.load(Ordering::Relaxed) {
        0 if millis() < LISTEN_UNTIL.load(Ordering::Relaxed) => 1,
        state => state as usize,
    }
}

/// Start the character on its own thread.
pub fn show() {
    thread::spawn(|| unsafe { window() });
}

unsafe extern "system" fn procedure(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Every visible pixel acts as the title bar, so the character can be dragged.
    if message == WM_NCHITTEST {
        return HTCAPTION as LRESULT;
    }
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}

unsafe fn window() {
    let class: Vec<u16> = "PowerCharacter\0".encode_utf16().collect();
    unsafe {
        let instance = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(procedure);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_SIZEALL);
        RegisterClassW(&wc);

        let mut area: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut _ as _, 0);
        let (width, height) = (orb::SIZE as i32, orb::SIZE as i32);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP | WS_VISIBLE,
            area.right - width - 16,
            area.bottom - height - 16,
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            eprintln!("character not shown: no window");
            return;
        }

        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height; // top row first
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let dc = CreateCompatibleDC(null_mut());
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() {
            eprintln!("character not shown: no bitmap");
            return;
        }
        SelectObject(dc, bitmap);

        let size = SIZE { cx: width, cy: height };
        let origin = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, orb::SIZE * orb::SIZE * 4);
        let (mut mood, mut angle, mut last) = (orb::MOODS[0], 0.0, Instant::now());
        let started = last;
        loop {
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
            let passed = last.elapsed().as_secs_f32().min(0.2);
            last = Instant::now();
            mood.toward(orb::MOODS[shown()], (passed * 6.0).min(1.0));
            angle += mood.spin * passed;
            orb::draw(mood, angle, started.elapsed().as_secs_f32(), pixels);
            UpdateLayeredWindow(hwnd, null_mut(), null(), &size, dc, &origin, 0, &blend, ULW_ALPHA);
            thread::sleep(Duration::from_millis(33));
        }
    }
}
