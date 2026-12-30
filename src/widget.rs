//! The floating hologram: a transparent always-on-top window with no buttons.
//! Small in the corner while idle; it opens up, with captions, while Power is busy.

#[cfg(windows)]
mod captions;
#[cfg(windows)]
mod cursor;
mod hologram;
mod settings;
mod words;

use std::{
    sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, AtomicU8, Ordering},
    time::{Duration, Instant},
};

#[cfg(windows)]
use std::{
    ptr::{null, null_mut},
    thread,
};
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
    Graphics::{Dwm::DwmFlush, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

#[cfg(windows)]
use self::{
    captions::{picture, Text},
    hologram::{colour, Hologram, Light, Mood},
};
pub use self::{
    hologram::TINTS,
    settings::{adjust, apply, look, look_after, restore, tell_page, tint_named, Look, FOLLOW_UP_MOST, ORB_RANGE, TEXT_RANGE},
    words::{heard, progress, said, saying, sounding},
};
#[cfg(windows)]
use crate::{log, system::wide};

/// How long the pointer rests on the open orb before it can be picked up: a click of Power's own is quicker.
const HOVER: Duration = Duration::from_millis(300);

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
/// Until when the settings page wants the hologram shown, open.
static PREVIEW_UNTIL: AtomicU64 = AtomicU64::new(0);

static STATE: AtomicU8 = AtomicU8::new(0);
static LISTEN_UNTIL: AtomicU64 = AtomicU64::new(0);
static AWAKE: AtomicBool = AtomicBool::new(false);
static OPEN_UNTIL: AtomicU64 = AtomicU64::new(0);
static LEVEL: AtomicU32 = AtomicU32::new(0);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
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
    crate::phone::state(state as u8);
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

/// Sound passing by, Power's or the owner's: the hologram moves with the loudest since the last frame.
pub fn sound(samples: &[f32]) {
    let level = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt() * 6.0;
    // The bits of positive floats sort like the floats themselves.
    LEVEL.fetch_max(level.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}

#[cfg(windows)]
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

#[cfg(windows)]
pub use cursor::point as pointer;
/// Power has no pointer of its own on this system yet.
#[cfg(not(windows))]
pub fn pointer(_x: i32, _y: i32) {}

/// The colour Power wears, as red, green and blue.
pub fn orb_colour() -> [u8; 3] {
    accent(hologram::TINTS[settings::look().tint].1).map(|c| (c * 255.0) as u8)
}

/// Show the hologram open for a moment, awake or not, to judge its size.
pub fn preview() {
    PREVIEW_UNTIL.store(millis() + 4000, Ordering::Relaxed);
}

#[cfg(windows)]
pub fn show() {
    thread::spawn(|| unsafe { window() });
}

#[cfg(windows)]
unsafe extern "system" fn procedure(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Every visible pixel acts as the title bar, so the hologram can be dragged.
    if message == WM_NCHITTEST {
        return HTCAPTION as LRESULT;
    }
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}

#[cfg(windows)]
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(windows)]
/// The resting orb, the open orb and the text, as shares of their designed sizes.
fn shares(look: Look) -> (f32, f32, f32) {
    (look.idle as f32 / 100.0, look.open as f32 / 100.0, look.text as f32 / 100.0)
}

#[cfg(windows)]
/// Where the window goes: from the corner spot (`home`) to the open size, kept on the screen.
fn place(home: POINT, area: RECT, scale: f32, look: Look, open: f32) -> RECT {
    let (idle, big, text) = shares(look);
    let small = SMALL * idle * scale;
    let (w, h) = ((WIDE * text).max(ORB * big) * scale, (ORB * big + (TALL - ORB) * text) * scale);
    let keep = |middle: f32, size: f32, low: i32, high: i32| (middle - size / 2.0).min(high as f32 - size).max(low as f32);
    let x = keep(home.x as f32 + small / 2.0, w, area.left, area.right);
    let y = keep(home.y as f32 + small / 2.0, h, area.top, area.bottom);
    let (left, top) = (mix(home.x as f32, x, open) as i32, mix(home.y as f32, y, open) as i32);
    RECT { left, top, right: left + mix(small, w, open) as i32, bottom: top + mix(small, h, open) as i32 }
}

/// The colour words are written in to go with a tint.
fn accent(tint: hologram::Tint) -> [f32; 3] {
    tint.map_or([1.0, 0.74, 0.28], |[faint, bright]| std::array::from_fn(|i| (faint[i] + bright[i]) / 2.0))
}

#[cfg(windows)]
/// The word and the mood that go with a state. `listening`: idle, but follow-ups need no wake phrase.
fn appearance(state: u8, listening: bool) -> (&'static str, Mood) {
    match state {
        2 => ("THINKING", Mood { spin: 1.9, pulse: 2.6, bright: 1.0, gather: 0.14 }),
        3 => ("SPEAKING", Mood { spin: 0.55, pulse: 1.1, bright: 1.1, gather: 0.0 }),
        1 => ("LISTENING", Mood { spin: 0.3, pulse: 0.7, bright: 0.95, gather: 0.05 }),
        _ if listening => ("LISTENING", Mood { spin: 0.3, pulse: 0.7, bright: 0.9, gather: 0.05 }),
        _ => ("ONLINE", Mood { spin: 0.16, pulse: 0.3, bright: 0.6, gather: 0.0 }),
    }
}

#[cfg(windows)]
fn in_indonesian(name: &str) -> &str {
    match name {
        "THINKING" => "BERPIKIR",
        "SPEAKING" => "BERBICARA",
        "LISTENING" => "MENDENGARKAN",
        other => other,
    }
}

#[cfg(windows)]
const RESTING: WINDOW_EX_STYLE = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;

#[cfg(windows)]
/// The window: where it is, and who gets the clicks on it.
struct Window {
    hwnd: HWND,
    scale: f32,
    /// The screen without the taskbar.
    area: RECT,
    /// The spot of the resting orb, and its share of the designed size.
    home: POINT,
    idle: f32,
    /// Where it was last put, the orb's place and reach in it, and since when the pointer rests there.
    placed: Option<(i32, i32)>,
    orb_at: (f32, f32, f32),
    hovered: Option<Instant>,
    through: bool,
}

#[cfg(windows)]
impl Window {
    unsafe fn create() -> Self {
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

            let idle = shares(look()).0;
            let small = (SMALL * idle * scale) as i32;
            let gap = (12.0 * scale) as i32;
            let corner = POINT { x: area.right - small - gap, y: area.bottom - small - gap };
            // Where it was left, if that is still on the screen.
            let home = look().at.map_or(corner, |(x, y)| within(x, y, small, area));
            let (name, x, y) = (class.as_ptr(), home.x, home.y);
            let hwnd = CreateWindowExW(RESTING, name, name, WS_POPUP, x, y, small, small, null_mut(), null_mut(), instance, null());
            Self { hwnd, scale, area, home, idle, placed: None, orb_at: (0.0, 0.0, 0.0), hovered: None, through: false }
        }
    }

    /// Where it is now. A window that is not where it was put has been dragged there.
    unsafe fn follow_drag(&mut self) -> RECT {
        unsafe {
            let mut now_at: RECT = std::mem::zeroed();
            GetWindowRect(self.hwnd, &mut now_at);
            if self.placed.is_some_and(|p| p != (now_at.left, now_at.top)) {
                SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut self.area as *mut _ as _, 0);
                let side = (SMALL * self.idle * self.scale) as i32;
                let (x, y) = (now_at.left + (now_at.right - now_at.left - side) / 2, now_at.top + (now_at.bottom - now_at.top - side) / 2);
                self.home = within(x, y, side, self.area);
                settings::moved(self.home.x, self.home.y);
            }
            now_at
        }
    }

    /// Open, it covers other windows, so clicks (Power's own too) pass through it, except on the orb once the pointer has
    /// rested there.
    unsafe fn pass_clicks(&mut self, now_at: RECT, open: f32) {
        unsafe {
            let mut pointer = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pointer);
            let (x, y, reach) = self.orb_at;
            let (dx, dy) = (pointer.x as f32 - now_at.left as f32 - x, pointer.y as f32 - now_at.top as f32 - y);
            self.hovered = (dx.hypot(dy) < reach).then(|| self.hovered.unwrap_or_else(Instant::now));
            let pass = open > 0.0 && self.hovered.is_none_or(|since| since.elapsed() < HOVER);
            if pass != self.through {
                self.through = pass;
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if pass { RESTING | WS_EX_TRANSPARENT } else { RESTING } as isize);
            }
        }
    }

    /// Grow from the middle, and stay on the screen.
    fn resize(&mut self, idle: f32) {
        if idle != self.idle {
            let (side, grown) = ((SMALL * idle * self.scale) as i32, (SMALL * (idle - self.idle) * self.scale / 2.0) as i32);
            self.home = within(self.home.x - grown, self.home.y - grown, side, self.area);
            self.idle = idle;
        }
    }

    unsafe fn put(&mut self, picture: HDC, view: &View, present: f32) {
        let size = SIZE { cx: view.width, cy: view.height };
        let (corner, origin) = (POINT { x: view.left, y: view.top }, POINT { x: 0, y: 0 });
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (present * 255.0) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        self.placed = Some((corner.x, corner.y));
        self.orb_at = (view.centre.0, view.centre.1, view.radius * 1.1);
        unsafe { UpdateLayeredWindow(self.hwnd, null_mut(), &corner, &size, picture, &origin, 0, &blend, ULW_ALPHA) };
    }
}

#[cfg(windows)]
/// A square `side` wide, moved onto the screen.
fn within(x: i32, y: i32, side: i32, area: RECT) -> POINT {
    POINT { x: x.min(area.right - side).max(area.left), y: y.min(area.bottom - side).max(area.top) }
}

#[cfg(windows)]
/// One frame: its place on the screen, and what goes where in it.
struct View {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    centre: (f32, f32),
    radius: f32,
    /// Where the captions begin, and how much of them shows.
    text_top: i32,
    shown: f32,
    scale: f32,
    tint: hologram::Tint,
}

#[cfg(windows)]
impl View {
    fn new(window: &Window, canvas: &Canvas, look: Look, open: f32) -> Self {
        let scale = window.scale;
        let (rest, big, _) = shares(look);
        let at = place(window.home, window.area, scale, look, open);
        let (width, height) = ((at.right - at.left).min(canvas.stride), (at.bottom - at.top).min(canvas.rows));
        let orb = mix(SMALL * rest, ORB * big, open);
        Self {
            left: at.left,
            top: at.top,
            width,
            height,
            centre: (width as f32 / 2.0, orb / 2.0 * scale),
            radius: orb * 0.36 * scale,
            text_top: (ORB * big * scale) as i32,
            shown: if look.captions { ((open - 0.7) / 0.3).clamp(0.0, 1.0) } else { 0.0 },
            scale,
            tint: TINTS[look.tint].1,
        }
    }
}

#[cfg(windows)]
/// What a frame is drawn on, with room for the largest sizes.
struct Canvas {
    dc: HDC,
    bits: *mut u8,
    stride: i32,
    rows: i32,
    text: Text,
    light: Vec<f32>,
    sides: Vec<f32>,
}

#[cfg(windows)]
impl Canvas {
    unsafe fn new(scale: f32) -> Option<Self> {
        let (orb, words) = (ORB_RANGE.1 as f32 / 100.0, TEXT_RANGE.1 as f32 / 100.0);
        let (stride, rows) = (((WIDE * words).max(ORB * orb) * scale) as i32, ((ORB * orb + (TALL - ORB) * words) * scale) as i32);
        let (dc, bits) = unsafe { picture(stride, rows) }?;
        let text = unsafe { Text::new((WIDE * words * scale) as i32, ((TALL - ORB) * words * scale) as i32) }?;
        Some(Self { dc, bits, stride, rows, text, light: vec![0.0; (stride * rows) as usize], sides: Vec::new() })
    }

    unsafe fn draw(&mut self, view: &View, hologram: &Hologram, mood: &Mood, level: f32) {
        let (width, height, scale) = (view.width, view.height, view.scale);
        let used = &mut self.light[..(width * height) as usize];
        used.fill(0.0);
        let light = &mut Light { pixels: used, width: width as usize, height: height as usize };
        hologram.draw(light, view.centre, view.radius, mood, level);

        // A dark backing keeps thin light readable over a white page.
        let bottom = (view.text_top + self.text.end) as f32 + 18.0 * scale;
        let out = unsafe { std::slice::from_raw_parts_mut(self.bits, (self.stride * self.rows * 4) as usize) };
        // Fades out over 24 px at the edges of the captions.
        let soft = |inside: f32| {
            let t = (inside / (14.0 * scale)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        // The words are laid over the light in their own colours: the owner's pale, Power's the orb's.
        let accent = accent(view.tint);
        let colours = [accent.map(|c| c * 0.75), [0.92, 0.94, 0.96], accent];
        let text = &self.text;
        let left = (width - text.width) / 2;
        let ink = text.coverage();
        self.sides.clear();
        self.sides.extend((0..width).map(|x| 0.98 * view.shown * soft((x as f32).min(width as f32 - x as f32))));
        for y in 0..height {
            let fy = y as f32;
            let edge = soft((fy - view.text_top as f32 + 24.0 * scale).min(bottom - fy));
            for x in 0..width {
                let (dx, dy) = ((x as f32 - view.centre.0) / (view.radius * 1.36), (fy - view.centre.1) / (view.radius * 1.36));
                let away2 = dx * dx + dy * dy;
                let round = if away2 < 1.0 { 0.8 * (1.0 - away2 * away2.sqrt()) } else { 0.0 };
                let backing = round.max(edge * self.sides[x as usize]);
                let mut pixel = colour(used[(y * width + x) as usize], backing, view.tint);
                let (tx, ty) = (x - left, y - view.text_top);
                if view.shown > 0.0 && ty >= 0 && ty < text.height && tx >= 0 && tx < text.width {
                    let cover = ink[((ty * text.stride + tx) * 4 + 1) as usize] as f32 / 255.0 * view.shown;
                    if cover > 0.0 {
                        let [r, g, b] = colours[text.part(ty)];
                        for (channel, value) in [b, g, r, 1.0].into_iter().enumerate() {
                            pixel[channel] = (value * cover * 255.0 + pixel[channel] as f32 * (1.0 - cover)) as u8;
                        }
                    }
                }
                let to = ((y * self.stride + x) * 4) as usize;
                out[to..to + 4].copy_from_slice(&pixel);
            }
        }
    }
}

#[cfg(windows)]
/// The processor and the memory, measured again every two seconds.
struct Vitals {
    system: Option<sysinfo::System>,
    said: String,
    at: Option<Instant>,
}

#[cfg(windows)]
impl Vitals {
    /// The three captions: the state with the time and the load, the owner's words, Power's words.
    fn captions(&mut self, name: &str, previewing: bool) -> [String; 3] {
        if self.at.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            self.at = Some(Instant::now());
            self.said = self.system.as_mut().map(measure).unwrap_or_default();
        }
        let t = log::now();
        let (mut you, mut power) = words::shown();
        if previewing && you.is_empty() {
            (you, power) = ("Show me how big you are.".into(), "This is my size when I am listening or talking.".into());
        }
        [format!("{name}   {:02}:{:02}{}", t.wHour, t.wMinute, self.said), you, power]
    }
}

#[cfg(windows)]
unsafe fn window() {
    unsafe {
        let mut window = Window::create();
        let Some(mut canvas) = Canvas::new(window.scale) else {
            return eprintln!("hologram not shown: no picture");
        };
        if window.hwnd.is_null() {
            return eprintln!("hologram not shown: no window");
        }
        WINDOW.store(window.hwnd as isize, Ordering::Relaxed);
        // "Animation effects" switched off in Windows: turn slowly and open at once.
        let mut lively: i32 = 1;
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut lively as *mut _ as _, 0);
        let calm = if lively == 0 { 0.15 } else { 1.0 };

        let mut hologram = Hologram::new();
        let mut mood = Mood { spin: 0.0, pulse: 0.0, bright: 0.0, gather: 0.5 };
        let (mut open, mut level, mut present) = (0.0f32, 0.0f32, 0.0f32);
        let mut vitals = Vitals { system: sysinfo::System::new().ok(), said: String::new(), at: None };
        let mut last = Instant::now();
        loop {
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
            let seconds = last.elapsed().as_secs_f32().min(0.1);
            last = Instant::now();

            let previewing = millis() < PREVIEW_UNTIL.load(Ordering::Relaxed);
            present = (present + if is_awake() || previewing { seconds } else { -seconds } / 0.6).clamp(0.0, 1.0);
            ShowWindow(window.hwnd, if present > 0.0 { SW_SHOWNOACTIVATE } else { SW_HIDE });
            if present == 0.0 {
                thread::sleep(Duration::from_millis(100));
                continue;
            }

            let state = STATE.load(Ordering::Relaxed);
            let now = millis();
            if state != 0 {
                OPEN_UNTIL.store(now + LINGER.as_millis() as u64, Ordering::Relaxed);
            }
            let look = look();
            let (name, target) = appearance(state, now < LISTEN_UNTIL.load(Ordering::Relaxed));
            let name = if look.indonesian() { in_indonesian(name) } else { name };
            mood.ease(target, (seconds * 5.0).min(1.0));
            let loud = f32::from_bits(LEVEL.swap(0, Ordering::Relaxed)) * if state == 0 { 0.3 } else { 1.0 };
            level += (loud - level) * (seconds * if loud > level { 25.0 } else { 7.0 }).min(1.0);

            let now_at = window.follow_drag();
            window.pass_clicks(now_at, open);
            let (idle, _, size) = shares(look);
            window.resize(idle);
            let margin = (18.0 * window.scale * size) as i32;
            canvas.text.fit((WIDE * size * window.scale) as i32 - margin * 2, window.scale * size);

            let goal = if previewing || now < OPEN_UNTIL.load(Ordering::Relaxed) { 1.0 } else { 0.0 };
            open += (goal - open) * if lively == 0 { 1.0 } else { (seconds * 9.0).min(1.0) };
            if (goal - open).abs() < 0.004 {
                open = goal;
            }
            let view = View::new(&window, &canvas, look, open);
            if view.shown > 0.0 {
                canvas.text.update(vitals.captions(name, previewing));
            }
            hologram.advance(seconds * calm, &mood);
            canvas.draw(&view, &hologram, &mood, level);
            window.put(canvas.dc, &view, present);
            // Small and idle it only turns slowly: half the frames look the same.
            let resting = open == 0.0 && goal == 0.0 && level < 0.02;
            thread::sleep(Duration::from_millis(if resting { 66 } else { 33 }).saturating_sub(last.elapsed()));
        }
    }
}

#[cfg(windows)]
fn measure(system: &mut sysinfo::System) -> String {
    system.refresh_cpu_usage();
    system.refresh_memory();
    let memory = system.used_memory() as f64 / system.total_memory().max(1) as f64 * 100.0;
    format!("   CPU {:.0}%   MEM {memory:.0}%", system.global_cpu_usage())
}

#[cfg(not(windows))]
pub fn unseen<T>(work: impl FnOnce() -> T) -> T {
    work()
}

#[cfg(not(windows))]
pub fn show() {}

#[cfg(windows)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_opens_without_leaving_the_screen() {
        let area = RECT { left: 0, top: 0, right: 2560, bottom: 1380 };
        for home in [POINT { x: 2360, y: 1180 }, POINT { x: 0, y: 0 }, POINT { x: 1200, y: 600 }] {
            let small = place(home, area, 1.5, look(), 0.0);
            assert_eq!((small.left, small.top, small.right - small.left), (home.x, home.y, 180));
            let open = place(home, area, 1.5, look(), 1.0);
            assert!(open.left >= 0 && open.top >= 0 && open.right <= 2560 && open.bottom <= 1380);
            assert_eq!(open.right - open.left, 570);
        }
    }
}
