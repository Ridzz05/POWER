//! The floating hologram: a transparent always-on-top window with no buttons.
//! Small in the corner while idle; it opens up, with captions, while Power is busy.

mod captions;
mod cursor;
mod hologram;
mod settings;
mod words;

use std::{
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, AtomicU8, Ordering},
    thread,
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
    Graphics::{Dwm::DwmFlush, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

use self::{
    captions::{picture, Text},
    hologram::{colour, Hologram, Light, Mood},
};
pub use self::{
    hologram::TINTS,
    settings::{adjust, apply, look, look_after, restore, tell_page, tint_named, Look, FOLLOW_UP_MOST, ORB_RANGE, TEXT_RANGE},
    words::{heard, progress, said, saying, sounding},
};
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

pub use cursor::point as pointer;

/// The colour Power wears, as red, green and blue.
pub fn orb_colour() -> [u8; 3] {
    accent(hologram::TINTS[settings::look().tint].1).map(|c| (c * 255.0) as u8)
}

/// Show the hologram open for a moment, awake or not, to judge its size.
pub fn preview() {
    PREVIEW_UNTIL.store(millis() + 4000, Ordering::Relaxed);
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

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The resting orb, the open orb and the text, as shares of their designed sizes.
fn shares(look: Look) -> (f32, f32, f32) {
    (look.idle as f32 / 100.0, look.open as f32 / 100.0, look.text as f32 / 100.0)
}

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

fn in_indonesian(name: &str) -> &str {
    match name {
        "THINKING" => "BERPIKIR",
        "SPEAKING" => "BERBICARA",
        "LISTENING" => "MENDENGARKAN",
        other => other,
    }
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

        let mut idle = shares(look()).0;
        let small = (SMALL * idle * scale) as i32;
        let gap = (12.0 * scale) as i32;
        let corner = POINT { x: area.right - small - gap, y: area.bottom - small - gap };
        // Where it was left, if that is still on the screen.
        let mut home = look()
            .at
            .map_or(corner, |(x, y)| POINT { x: x.min(area.right - small).max(area.left), y: y.min(area.bottom - small).max(area.top) });
        let resting = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(
            resting,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            home.x,
            home.y,
            small,
            small,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        // Room for the largest sizes.
        let (orb, words) = (ORB_RANGE.1 as f32 / 100.0, TEXT_RANGE.1 as f32 / 100.0);
        let (stride, rows) = (((WIDE * words).max(ORB * orb) * scale) as i32, ((ORB * orb + (TALL - ORB) * words) * scale) as i32);
        let (Some((dc, bits)), Some(mut text)) =
            (picture(stride, rows), Text::new((WIDE * words * scale) as i32, ((TALL - ORB) * words * scale) as i32))
        else {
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
        // Where the window was last put, the orb's place in it, and the pointer resting there.
        let mut placed: Option<(i32, i32)> = None;
        let (mut orb_at, mut hovered, mut through) = ((0.0f32, 0.0f32, 0.0f32), None::<Instant>, false);
        loop {
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
            let seconds = last.elapsed().as_secs_f32().min(0.1);
            last = Instant::now();

            let previewing = millis() < PREVIEW_UNTIL.load(Ordering::Relaxed);
            present = (present + if is_awake() || previewing { seconds } else { -seconds } / 0.6).clamp(0.0, 1.0);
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
            let (name, target) = appearance(state, now < LISTEN_UNTIL.load(Ordering::Relaxed));
            let name = if look().indonesian() { in_indonesian(name) } else { name };
            mood.ease(target, (seconds * 5.0).min(1.0));
            let loud = f32::from_bits(LEVEL.swap(0, Ordering::Relaxed)) * if state == 0 { 0.3 } else { 1.0 };
            level += (loud - level) * (seconds * if loud > level { 25.0 } else { 7.0 }).min(1.0);

            // A window that is not where it was put has been dragged there.
            let mut now_at: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut now_at);
            if placed.is_some_and(|p| p != (now_at.left, now_at.top)) {
                SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut _ as _, 0);
                let side = (SMALL * idle * scale) as i32;
                home = POINT {
                    x: (now_at.left + (now_at.right - now_at.left - side) / 2).min(area.right - side).max(area.left),
                    y: (now_at.top + (now_at.bottom - now_at.top - side) / 2).min(area.bottom - side).max(area.top),
                };
                settings::moved(home.x, home.y);
            }
            // Open, it covers other windows, so clicks (Power's own too) pass through it, except
            // on the orb once the pointer has rested there.
            let mut pointer = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pointer);
            let (dx, dy) = (pointer.x as f32 - now_at.left as f32 - orb_at.0, pointer.y as f32 - now_at.top as f32 - orb_at.1);
            hovered = (dx.hypot(dy) < orb_at.2).then(|| hovered.unwrap_or_else(Instant::now));
            let pass = open > 0.0 && hovered.is_none_or(|since| since.elapsed() < HOVER);
            if pass != through {
                through = pass;
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, if pass { resting | WS_EX_TRANSPARENT } else { resting } as isize);
            }

            let look = look();
            let (rest, big, size) = shares(look);
            if rest != idle {
                // Grow from the middle, and stay on the screen.
                let (side, grown) = ((SMALL * rest * scale) as i32, (SMALL * (rest - idle) * scale / 2.0) as i32);
                home.x = (home.x - grown).min(area.right - side).max(area.left);
                home.y = (home.y - grown).min(area.bottom - side).max(area.top);
                idle = rest;
            }
            let text_top = (ORB * big * scale) as i32;
            let margin = (18.0 * scale * size) as i32;
            text.fit((WIDE * size * scale) as i32 - margin * 2, scale * size);
            let tint = TINTS[look.tint].1;

            let goal = if previewing || now < OPEN_UNTIL.load(Ordering::Relaxed) { 1.0 } else { 0.0 };
            open += (goal - open) * if lively == 0 { 1.0 } else { (seconds * 9.0).min(1.0) };
            if (goal - open).abs() < 0.004 {
                open = goal;
            }
            let at = place(home, area, scale, look, open);
            let (width, height) = ((at.right - at.left).min(stride), (at.bottom - at.top).min(rows));
            let radius = mix(SMALL * rest, ORB * big, open) * 0.36 * scale;
            let centre = (width as f32 / 2.0, mix(SMALL * rest, ORB * big, open) / 2.0 * scale);
            orb_at = (centre.0, centre.1, radius * 1.1);
            hologram.advance(seconds * calm, &mood);
            let used = &mut light[..(width * height) as usize];
            used.fill(0.0);
            hologram.draw(&mut Light { pixels: used, width: width as usize, height: height as usize }, centre, radius, &mood, level);

            let shown = if look.captions { ((open - 0.7) / 0.3).clamp(0.0, 1.0) } else { 0.0 };
            if shown > 0.0 {
                if vitals_at.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                    vitals_at = Some(Instant::now());
                    vitals = system.as_mut().map(measure).unwrap_or_default();
                }
                let t = log::now();
                let (mut you, mut power) = words::shown();
                if previewing && you.is_empty() {
                    (you, power) = ("Show me how big you are.".into(), "This is my size when I am listening or talking.".into());
                }
                text.update([format!("{name}   {:02}:{:02}{vitals}", t.wHour, t.wMinute), you, power]);
            }

            // A dark backing keeps thin light readable over a white page.
            let bottom = (text_top + text.end) as f32 + 18.0 * scale;
            let out = std::slice::from_raw_parts_mut(bits, (stride * rows * 4) as usize);
            // Fades out over 24 px at the edges of the captions.
            let soft = |inside: f32| {
                let t = (inside / (14.0 * scale)).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            // The words are laid over the light in their own colours: the owner's pale, Power's the orb's.
            let accent = accent(tint);
            let colours = [accent.map(|c| c * 0.75), [0.92, 0.94, 0.96], accent];
            let left = (width - text.width) / 2;
            let ink = text.coverage();
            sides.clear();
            sides.extend((0..width).map(|x| 0.98 * shown * soft((x as f32).min(width as f32 - x as f32))));
            for y in 0..height {
                let fy = y as f32;
                let edge = soft((fy - text_top as f32 + 24.0 * scale).min(bottom - fy));
                for x in 0..width {
                    let (dx, dy) = ((x as f32 - centre.0) / (radius * 1.36), (fy - centre.1) / (radius * 1.36));
                    let away2 = dx * dx + dy * dy;
                    let round = if away2 < 1.0 { 0.8 * (1.0 - away2 * away2.sqrt()) } else { 0.0 };
                    let backing = round.max(edge * sides[x as usize]);
                    let to = ((y * stride + x) * 4) as usize;
                    let mut pixel = colour(used[(y * width + x) as usize], backing, tint);
                    let (tx, ty) = (x - left, y - text_top);
                    if shown > 0.0 && ty >= 0 && ty < text.height && tx >= 0 && tx < text.width {
                        let cover = ink[((ty * text.stride + tx) * 4 + 1) as usize] as f32 / 255.0 * shown;
                        if cover > 0.0 {
                            let [r, g, b] = colours[text.part(ty)];
                            for (channel, value) in [b, g, r, 1.0].into_iter().enumerate() {
                                pixel[channel] = (value * cover * 255.0 + pixel[channel] as f32 * (1.0 - cover)) as u8;
                            }
                        }
                    }
                    out[to..to + 4].copy_from_slice(&pixel);
                }
            }
            let size = SIZE { cx: width, cy: height };
            let (corner, origin) = (POINT { x: at.left, y: at.top }, POINT { x: 0, y: 0 });
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: (present * 255.0) as u8,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            placed = Some((corner.x, corner.y));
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
            let small = place(home, area, 1.5, look(), 0.0);
            assert_eq!((small.left, small.top, small.right - small.left), (home.x, home.y, 180));
            let open = place(home, area, 1.5, look(), 1.0);
            assert!(open.left >= 0 && open.top >= 0 && open.right <= 2560 && open.bottom <= 1380);
            assert_eq!(open.right - open.left, 570);
        }
    }
}
