//! The floating character: a transparent always-on-top window with no buttons.

use std::{
    io::BufReader,
    path::Path,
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

#[derive(Clone, Copy)]
pub enum State {
    Idle,
    Listening,
    Thinking,
    Speaking,
}

const NAMES: [&str; 4] = ["idle", "listening", "thinking", "speaking"];
const FRAMES: usize = 16;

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

struct Frames {
    width: i32,
    height: i32,
    /// Premultiplied BGRA, as Windows wants it; `[state][frame]`.
    pixels: Vec<Vec<Vec<u8>>>,
}

fn load(dir: &Path) -> Result<Frames, String> {
    let mut size = None;
    let mut pixels = Vec::new();
    for name in NAMES {
        let mut frames = Vec::new();
        for i in 0..FRAMES {
            let path = dir.join(name).join(format!("{i:02}.png"));
            let fail = |e: String| format!("{}: {e}", path.display());
            let file = std::fs::File::open(&path).map_err(|e| fail(e.to_string()))?;
            let mut reader = png::Decoder::new(BufReader::new(file)).read_info().map_err(|e| fail(e.to_string()))?;
            let mut buffer = vec![0; reader.output_buffer_size().ok_or_else(|| fail("too large".into()))?];
            let info = reader.next_frame(&mut buffer).map_err(|e| fail(e.to_string()))?;
            if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
                return Err(fail("not an 8-bit RGBA image".into()));
            }
            if *size.get_or_insert((info.width, info.height)) != (info.width, info.height) {
                return Err(fail("frames differ in size".into()));
            }
            for p in buffer.chunks_exact_mut(4) {
                let a = p[3] as u16;
                let [r, g, b] = [p[0], p[1], p[2]].map(|c| (c as u16 * a / 255) as u8);
                p[..3].copy_from_slice(&[b, g, r]);
            }
            frames.push(buffer);
        }
        pixels.push(frames);
    }
    let (width, height) = size.ok_or("no frames")?;
    Ok(Frames { width: width as i32, height: height as i32, pixels })
}

/// Start the character on its own thread. Without its images Power runs without it.
pub fn show(dir: &Path) {
    match load(dir) {
        Ok(frames) => {
            thread::spawn(move || unsafe { window(frames) });
        }
        Err(e) => eprintln!("character not shown: {e}"),
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Every visible pixel acts as the title bar, so the character can be dragged.
    if message == WM_NCHITTEST {
        return HTCAPTION as LRESULT;
    }
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}

unsafe fn window(frames: Frames) {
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
        let (width, height) = (frames.width, frames.height);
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
        let mut tick = 0;
        loop {
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
            let frame = &frames.pixels[shown()][tick % FRAMES];
            std::ptr::copy_nonoverlapping(frame.as_ptr(), bits as *mut u8, frame.len());
            UpdateLayeredWindow(hwnd, null_mut(), null(), &size, dc, &origin, 0, &blend, ULW_ALPHA);
            tick += 1;
            thread::sleep(Duration::from_millis(80));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_has_all_its_frames() {
        let frames = load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/character")).unwrap();
        assert_eq!(frames.pixels.len(), 4);
        assert!(frames.pixels.iter().all(|s| s.len() == FRAMES));
    }
}
