//! The floating hologram: a transparent always-on-top window with no buttons.
//! Small in the corner while idle; it opens up, with captions, while Power is busy.

use std::{
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, AtomicU8, Ordering},
        Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
    Graphics::{Dwm::DwmFlush, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

use crate::{
    hologram::{colour, Hologram, Light, Mood},
    log,
};

#[derive(Clone, Copy)]
pub enum State {
    Idle,
    Listening,
    Thinking,
    Speaking,
}

/// How long the captions stay after Power has finished.
const LINGER: Duration = Duration::from_secs(6);
// Sizes at 100 % display scaling.
const SMALL: f32 = 120.0;
const WIDE: f32 = 380.0;
const TALL: f32 = 520.0;
const ORB: f32 = 330.0;

static STATE: AtomicU8 = AtomicU8::new(0);
static LISTEN_UNTIL: AtomicU64 = AtomicU64::new(0);
static AWAKE: AtomicBool = AtomicBool::new(false);
static OPEN_UNTIL: AtomicU64 = AtomicU64::new(0);
static LEVEL: AtomicU32 = AtomicU32::new(0);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// What the owner said, and what Power answers.
static CAPTION: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));

/// Awake the hologram fades in; asleep it fades out and is gone.
pub fn awake(awake: bool) {
    AWAKE.store(awake, Ordering::Relaxed);
}

pub fn is_awake() -> bool {
    AWAKE.load(Ordering::Relaxed)
}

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

/// The owner's words; they start a new exchange.
pub fn heard(text: &str) {
    *CAPTION.lock().unwrap() = (text.to_string(), String::new());
}

pub fn saying(text: &str) {
    CAPTION.lock().unwrap().1 = text.to_string();
}

/// Sound passing by, Power's or the owner's: the hologram moves with the loudest since the last frame.
pub fn sound(samples: &[f32]) {
    let level = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt() * 6.0;
    // The bits of positive floats sort like the floats themselves.
    LEVEL.fetch_max(level.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}

/// Do something, such as a screenshot for the model, that must see what is behind the hologram.
pub fn unseen<T>(work: impl FnOnce() -> T) -> T {
    let hwnd = WINDOW.load(Ordering::Relaxed) as HWND;
    if hwnd.is_null() {
        return work();
    }
    unsafe {
        SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        // It takes effect with a new frame of the desktop; the first may already be under way.
        DwmFlush();
        DwmFlush();
    }
    let result = work();
    unsafe { SetWindowDisplayAffinity(hwnd, WDA_NONE) };
    result
}

pub fn show() {
    thread::spawn(|| unsafe { window() });
}

unsafe extern "system" fn procedure(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Every visible pixel acts as the title bar, so the hologram can be dragged.
    if message == WM_NCHITTEST {
        return HTCAPTION as LRESULT;
    }
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}

/// A picture GDI can draw on, top row first.
unsafe fn picture(width: i32, height: i32) -> Option<(HDC, *mut u8)> {
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let dc = CreateCompatibleDC(null_mut());
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() {
            return None;
        }
        SelectObject(dc, bitmap);
        Some((dc, bits as *mut u8))
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// The captions: white on black, read back as how much light each pixel gets.
struct Text {
    dc: HDC,
    bits: *mut u8,
    fonts: [HFONT; 3],
    scale: f32,
    width: i32,
    height: i32,
    /// Where the last line ends.
    end: i32,
    drawn: [String; 3],
}

impl Text {
    unsafe fn new(width: i32, height: i32, scale: f32) -> Option<Self> {
        unsafe {
            let (dc, bits) = picture(width, height)?;
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x00FF_FFFF);
            let face = wide("Bahnschrift");
            let fonts = [12.0, 14.0, 18.0].map(|size| {
                CreateFontW(-(size * scale) as i32, 0, 0, 0, FW_NORMAL as i32, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0,
                    ANTIALIASED_QUALITY as u32, 0, face.as_ptr())
            });
            Some(Self { dc, bits, fonts, scale, width, height, end: 0, drawn: Default::default() })
        }
    }

    /// Status, the owner's words, Power's words, from top to bottom.
    unsafe fn update(&mut self, lines: [String; 3]) {
        if self.drawn == lines {
            return;
        }
        unsafe {
            std::ptr::write_bytes(self.bits, 0, (self.width * self.height * 4) as usize);
            let mut top = 0;
            // The most each part may take, so that a long answer cannot push the rest out.
            for ((line, font), most) in lines.iter().zip(self.fonts).zip([18.0, 38.0, 114.0]) {
                if line.is_empty() {
                    continue;
                }
                SelectObject(self.dc, font);
                let text = wide(line);
                let style = DT_CENTER | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL | DT_END_ELLIPSIS;
                let bottom = (top + (most * self.scale) as i32).min(self.height);
                let mut area = RECT { left: 0, top, right: self.width, bottom };
                DrawTextW(self.dc, text.as_ptr(), -1, &mut area, style);
                let mut used = RECT { left: 0, top, right: self.width, bottom };
                DrawTextW(self.dc, text.as_ptr(), -1, &mut used, style | DT_CALCRECT);
                top = used.bottom.min(bottom) + (5.0 * self.scale) as i32;
            }
            self.end = top;
            GdiFlush();
        }
        self.drawn = lines;
    }

    fn coverage(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, (self.width * self.height * 4) as usize) }
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Where the window goes: from the corner spot (`home`) to the open size, kept on the screen.
fn place(home: POINT, area: RECT, scale: f32, open: f32) -> RECT {
    let small = SMALL * scale;
    let (w, h) = (WIDE * scale, TALL * scale);
    let keep = |middle: f32, size: f32, low: i32, high: i32| (middle - size / 2.0).min(high as f32 - size).max(low as f32);
    let x = keep(home.x as f32 + small / 2.0, w, area.left, area.right);
    let y = keep(home.y as f32 + small / 2.0, h, area.top, area.bottom);
    let (left, top) = (mix(home.x as f32, x, open) as i32, mix(home.y as f32, y, open) as i32);
    RECT { left, top, right: left + mix(small, w, open) as i32, bottom: top + mix(small, h, open) as i32 }
}

unsafe fn window() {
    let class = wide("PowerHologram");
    unsafe {
        let instance = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(procedure);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_SIZEALL);
        RegisterClassW(&wc);

        let screen = GetDC(null_mut());
        let scale = GetDeviceCaps(screen, LOGPIXELSX as i32) as f32 / 96.0;
        ReleaseDC(null_mut(), screen);
        let mut area: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut _ as _, 0);
        // "Animation effects" switched off in Windows: turn slowly and open at once.
        let mut lively: i32 = 1;
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut lively as *mut _ as _, 0);
        let calm = if lively == 0 { 0.15 } else { 1.0 };

        let small = (SMALL * scale) as i32;
        let gap = (12.0 * scale) as i32;
        let mut home = POINT { x: area.right - small - gap, y: area.bottom - small - gap };
        let resting = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(resting, class.as_ptr(), class.as_ptr(), WS_POPUP, home.x, home.y, small, small,
            null_mut(), null_mut(), instance, null());
        let (stride, rows) = ((WIDE * scale) as i32, (TALL * scale) as i32);
        let margin = (18.0 * scale) as i32;
        let text_top = (ORB * scale) as i32;
        let (Some((dc, bits)), Some(mut text)) = (picture(stride, rows), Text::new(stride - margin * 2, rows - text_top - margin / 2, scale)) else {
            return eprintln!("hologram not shown: no picture");
        };
        if hwnd.is_null() {
            return eprintln!("hologram not shown: no window");
        }
        WINDOW.store(hwnd as isize, Ordering::Relaxed);

        let mut hologram = Hologram::new();
        let mut mood = Mood { spin: 0.0, pulse: 0.0, bright: 0.0, gather: 0.5 };
        let (mut open, mut level, mut present) = (0.0f32, 0.0f32, 0.0f32);
        let mut light = vec![0.0f32; (stride * rows) as usize];
        let mut sides = Vec::new();
        let mut system = sysinfo::System::new().ok();
        let (mut vitals, mut vitals_at) = (String::new(), None::<Instant>);
        let mut last = Instant::now();
        loop {
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
            let seconds = last.elapsed().as_secs_f32().min(0.1);
            last = Instant::now();

            present = (present + if is_awake() { seconds } else { -seconds } / 0.6).clamp(0.0, 1.0);
            ShowWindow(hwnd, if present > 0.0 { SW_SHOWNOACTIVATE } else { SW_HIDE });
            if present == 0.0 {
                thread::sleep(Duration::from_millis(100));
                continue;
            }

            let state = STATE.load(Ordering::Relaxed);
            let now = millis();
            if state != 0 {
                OPEN_UNTIL.store(now + LINGER.as_millis() as u64, Ordering::Relaxed);
            }
            let (name, target) = match state {
                2 => ("THINKING", Mood { spin: 1.9, pulse: 2.6, bright: 1.0, gather: 0.14 }),
                3 => ("SPEAKING", Mood { spin: 0.55, pulse: 1.1, bright: 1.1, gather: 0.0 }),
                1 => ("LISTENING", Mood { spin: 0.3, pulse: 0.7, bright: 0.95, gather: 0.05 }),
                _ if now < LISTEN_UNTIL.load(Ordering::Relaxed) => ("LISTENING", Mood { spin: 0.3, pulse: 0.7, bright: 0.9, gather: 0.05 }),
                _ => ("ONLINE", Mood { spin: 0.16, pulse: 0.3, bright: 0.6, gather: 0.0 }),
            };
            mood.ease(target, (seconds * 5.0).min(1.0));
            let loud = f32::from_bits(LEVEL.swap(0, Ordering::Relaxed)) * if state == 0 { 0.3 } else { 1.0 };
            level += (loud - level) * (seconds * if loud > level { 25.0 } else { 7.0 }).min(1.0);

            // While small it can be dragged; remember where it was left.
            if open == 0.0 {
                let mut at: RECT = std::mem::zeroed();
                GetWindowRect(hwnd, &mut at);
                home = POINT { x: at.left, y: at.top };
                SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut _ as _, 0);
            }
            let before = open;
            let goal = if now < OPEN_UNTIL.load(Ordering::Relaxed) { 1.0 } else { 0.0 };
            open += (goal - open) * if lively == 0 { 1.0 } else { (seconds * 9.0).min(1.0) };
            if (goal - open).abs() < 0.004 {
                open = goal;
            }
            // Open, it covers other windows, so clicks (Power's own too) must pass through it.
            if (before > 0.0) != (open > 0.0) {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, if open > 0.0 { resting | WS_EX_TRANSPARENT } else { resting } as isize);
            }

            let at = place(home, area, scale, open);
            let (width, height) = ((at.right - at.left).min(stride), (at.bottom - at.top).min(rows));
            let radius = mix(SMALL * 0.36, ORB * 0.36, open) * scale;
            let centre = (width as f32 / 2.0, mix(SMALL / 2.0, ORB / 2.0, open) * scale);
            hologram.advance(seconds * calm, &mood);
            let used = &mut light[..(width * height) as usize];
            used.fill(0.0);
            hologram.draw(&mut Light { pixels: used, width: width as usize, height: height as usize }, centre, radius, &mood, level);

            let shown = ((open - 0.7) / 0.3).clamp(0.0, 1.0);
            if shown > 0.0 {
                if vitals_at.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                    vitals_at = Some(Instant::now());
                    vitals = system.as_mut().map(measure).unwrap_or_default();
                }
                let t = log::now();
                let (you, power) = CAPTION.lock().unwrap().clone();
                text.update([format!("{name}   {:02}:{:02}{vitals}", t.wHour, t.wMinute), you, power]);
                let left = (width - text.width) / 2;
                for (i, pixel) in text.coverage().chunks_exact(4).enumerate() {
                    let (x, y) = (i as i32 % text.width + left, i as i32 / text.width + text_top);
                    if pixel[1] > 0 && x >= 0 && x < width && y < height {
                        used[(y * width + x) as usize] += pixel[1] as f32 / 255.0 * 2.2 * shown;
                    }
                }
            }

            // A dark backing keeps thin light readable over a white page.
            let bottom = (text_top + text.end) as f32 + 18.0 * scale;
            let out = std::slice::from_raw_parts_mut(bits, (stride * rows * 4) as usize);
            // Fades out over 24 px at the edges of the captions.
            let soft = |inside: f32| {
                let t = (inside / (24.0 * scale)).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            sides.clear();
            sides.extend((0..width).map(|x| 0.78 * shown * soft((x as f32).min(width as f32 - x as f32))));
            for y in 0..height {
                let fy = y as f32;
                let edge = soft((fy - text_top as f32 + 24.0 * scale).min(bottom - fy));
                for x in 0..width {
                    let (dx, dy) = ((x as f32 - centre.0) / (radius * 1.36), (fy - centre.1) / (radius * 1.36));
                    let away2 = dx * dx + dy * dy;
                    let round = if away2 < 1.0 { 0.8 * (1.0 - away2 * away2.sqrt()) } else { 0.0 };
                    let backing = round.max(edge * sides[x as usize]);
                    let to = ((y * stride + x) * 4) as usize;
                    out[to..to + 4].copy_from_slice(&colour(used[(y * width + x) as usize], backing));
                }
            }
            let size = SIZE { cx: width, cy: height };
            let (corner, origin) = (POINT { x: at.left, y: at.top }, POINT { x: 0, y: 0 });
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (present * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(hwnd, null_mut(), &corner, &size, dc, &origin, 0, &blend, ULW_ALPHA);
            // Small and idle it only turns slowly: half the frames look the same.
            let resting = open == 0.0 && goal == 0.0 && level < 0.02;
            thread::sleep(Duration::from_millis(if resting { 66 } else { 33 }).saturating_sub(last.elapsed()));
        }
    }
}

fn measure(system: &mut sysinfo::System) -> String {
    system.refresh_cpu_usage();
    system.refresh_memory();
    let memory = system.used_memory() as f64 / system.total_memory().max(1) as f64 * 100.0;
    format!("   CPU {:.0}%   MEM {memory:.0}%", system.global_cpu_usage())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_opens_without_leaving_the_screen() {
        let area = RECT { left: 0, top: 0, right: 2560, bottom: 1380 };
        for home in [POINT { x: 2360, y: 1180 }, POINT { x: 0, y: 0 }, POINT { x: 1200, y: 600 }] {
            let small = place(home, area, 1.5, 0.0);
            assert_eq!((small.left, small.top, small.right - small.left), (home.x, home.y, 180));
            let open = place(home, area, 1.5, 1.0);
            assert!(open.left >= 0 && open.top >= 0 && open.right <= 2560 && open.bottom <= 1380);
            assert_eq!(open.right - open.left, 570);
        }
    }
}
