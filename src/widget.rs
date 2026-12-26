//! The floating character: a transparent always-on-top window with no buttons.

use std::{
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering},
        Mutex,
    },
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

use serde_json::{json, Value};

use crate::{captions::Captions, config, orb};

const SMALLEST: usize = 100;
const LARGEST: usize = 480;
const STEP: usize = 20;
const COLOURS: [&str; 7] = ["gold", "blue", "red", "green", "purple", "pink", "white"];

/// How the owner likes it, kept in `settings.json`.
#[derive(Clone)]
struct Settings {
    size: usize,
    colour: String,
    captions: bool,
}

static SETTINGS: Mutex<Option<Settings>> = Mutex::new(None);

impl Settings {
    fn read(text: &str) -> Self {
        let file: Value = serde_json::from_str(text).unwrap_or_default();
        Self {
            size: file["size"].as_u64().map_or(180, |s| (s as usize).clamp(SMALLEST, LARGEST) / 4 * 4),
            colour: file["colour"].as_str().filter(|c| orb::palette(c).is_some()).unwrap_or("gold").into(),
            captions: file["captions"].as_bool().unwrap_or(true),
        }
    }

    /// "bigger", "smaller", a colour, "next_colour", "captions_on" or "captions_off".
    fn change(&mut self, to: &str) -> Result<(), String> {
        match to {
            "bigger" => self.size = (self.size + STEP * 2).min(LARGEST),
            "smaller" => self.size = self.size.saturating_sub(STEP * 2).max(SMALLEST),
            "wheel_up" => self.size = (self.size + STEP).min(LARGEST),
            "wheel_down" => self.size = self.size.saturating_sub(STEP).max(SMALLEST),
            "next_colour" => {
                let at = COLOURS.iter().position(|c| *c == self.colour).map_or(0, |i| i + 1);
                self.colour = COLOURS[at % COLOURS.len()].into();
            }
            "captions_on" => self.captions = true,
            "captions_off" => self.captions = false,
            colour if orb::palette(colour).is_some() => self.colour = colour.into(),
            other => return Err(format!("I cannot change the orb to {other}.")),
        }
        Ok(())
    }
}

fn settings() -> Settings {
    SETTINGS
        .lock()
        .unwrap()
        .get_or_insert_with(|| Settings::read(&std::fs::read_to_string(config::root().join("settings.json")).unwrap_or_default()))
        .clone()
}

/// Change the look and remember it.
/// Returns what to tell the owner.
pub fn adjust(to: &str) -> Result<&'static str, String> {
    let mut new = settings();
    let to = to.trim().to_lowercase();
    new.change(&to)?;
    let file = json!({"size": new.size, "colour": new.colour, "captions": new.captions});
    if let Err(e) = std::fs::write(config::root().join("settings.json"), format!("{file:#}\n")) {
        eprintln!("settings not saved: {e}");
    }
    *SETTINGS.lock().unwrap() = Some(new);
    Ok(match to.as_str() {
        "captions_on" => "Captions are on.",
        "captions_off" => "Captions are hidden.",
        _ => "Done.",
    })
}

#[derive(Clone, Copy)]
pub enum State {
    Idle,
    Listening,
    Thinking,
    Speaking,
}

static STATE: AtomicU8 = AtomicU8::new(0);
static LISTEN_UNTIL: AtomicU64 = AtomicU64::new(0);
static AWAKE: AtomicBool = AtomicBool::new(false);
/// How many are looking at the screen, and whether the windows have got out of the way.
static LOOKING: AtomicUsize = AtomicUsize::new(0);
static HIDDEN: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);

/// While this lives the orb and captions are off the screen: Dude must not see them, nor click them.
pub struct OutOfSight;

pub fn out_of_sight() -> OutOfSight {
    LOOKING.fetch_add(1, Ordering::SeqCst);
    if RUNNING.load(Ordering::SeqCst) {
        let asked = Instant::now();
        // Not for ever: the window thread stands still while the orb is being dragged.
        while !HIDDEN.load(Ordering::SeqCst) && asked.elapsed() < Duration::from_millis(500) {
            thread::sleep(Duration::from_millis(10));
        }
        thread::sleep(Duration::from_millis(50)); // until the desktop is redrawn without them
    }
    OutOfSight
}

impl Drop for OutOfSight {
    fn drop(&mut self) {
        LOOKING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Seconds to surface or to sink.
const SURFACING: f32 = 0.7;

/// Awake the orb rises into view; asleep it sinks and is gone.
pub fn awake(awake: bool) {
    AWAKE.store(awake, Ordering::Relaxed);
}

pub fn is_awake() -> bool {
    AWAKE.load(Ordering::Relaxed)
}

/// How far up, 0 to 1, with a little overshoot at the top (and so a little hop before sinking).
fn surfaced(t: f32) -> f32 {
    let u = t - 1.0;
    1.0 + 2.0 * u * u * u + u * u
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
    // Wheel resizes, right click changes colour.
    if message == WM_MOUSEWHEEL {
        let _ = adjust(if (w >> 16) as u16 as i16 > 0 { "wheel_up" } else { "wheel_down" });
        return 0;
    }
    if message == WM_NCRBUTTONUP {
        let _ = adjust("next_colour");
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}

unsafe fn window() {
    let class: Vec<u16> = "DudeCharacter\0".encode_utf16().collect();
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
        let (width, height) = (settings().size as i32, settings().size as i32);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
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
        info.bmiHeader.biWidth = LARGEST as i32;
        info.bmiHeader.biHeight = -(LARGEST as i32); // top row first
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

        let canvas = std::slice::from_raw_parts_mut(bits as *mut u8, LARGEST * LARGEST * 4);
        let origin = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let mut captions = Captions::new();
        let (mut light, mut pixels) = (orb::Light::default(), Vec::new());
        let (mut mood, mut angle, mut last) = (orb::MOODS[0], 0.0, Instant::now());
        let started = last;
        let mut drawn = settings().size;
        let (mut up, mut shown_window) = (0.0f32, false);
        RUNNING.store(true, Ordering::SeqCst);
        loop {
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
            HIDDEN.store(false, Ordering::SeqCst);
            if LOOKING.load(Ordering::SeqCst) > 0 {
                ShowWindow(hwnd, SW_HIDE);
                shown_window = false;
                captions.hide();
                HIDDEN.store(true, Ordering::SeqCst);
                thread::sleep(Duration::from_millis(15));
                continue;
            }
            let passed = last.elapsed().as_secs_f32().min(0.2);
            last = Instant::now();
            let (look, state) = (settings(), shown());
            let palette = orb::palette(&look.colour).unwrap_or([[1.0; 3]; 2]);
            mood.toward(orb::MOODS[state], (passed * 6.0).min(1.0));
            angle += mood.spin * passed;

            let step = if is_awake() { passed } else { -passed } / SURFACING;
            up = (up + step).clamp(0.0, 1.0);
            if up == 0.0 {
                if shown_window {
                    ShowWindow(hwnd, SW_HIDE);
                    shown_window = false;
                }
            } else {
                let side = look.size;
                pixels.resize(side * side * 4, 0);
                orb::draw(&mut light, mood, angle, started.elapsed().as_secs_f32(), side, palette, &mut pixels);
                // Rising from below the window's lower edge, as out of water.
                let sunk = ((1.0 - surfaced(up)) * side as f32) as isize;
                for row in 0..side {
                    let to = &mut canvas[row * LARGEST * 4..][..side * 4];
                    match usize::try_from(row as isize - sunk).ok().filter(|from| *from < side) {
                        Some(from) => to.copy_from_slice(&pixels[from * side * 4..][..side * 4]),
                        None => to.fill(0),
                    }
                }
                // A new size grows from the middle, where the owner left it.
                let mut at: RECT = std::mem::zeroed();
                GetWindowRect(hwnd, &mut at);
                let grown = (side as i32 - drawn as i32) / 2;
                let position = POINT { x: at.left - grown, y: at.top - grown };
                drawn = side;
                let size = SIZE { cx: side as i32, cy: side as i32 };
                let fade = BLENDFUNCTION { SourceConstantAlpha: (up.min(1.0) * 255.0) as u8, ..blend };
                UpdateLayeredWindow(hwnd, null_mut(), &position, &size, dc, &origin, 0, &fade, ULW_ALPHA);
                if !shown_window {
                    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    shown_window = true;
                }
            }

            let mut orb_at: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut orb_at);
            // Halfway between the orb's faint and bright light reads as its colour.
            let accent = std::array::from_fn(|i| (palette[0][i] + palette[1][i]) / 2.0);
            let appearing = captions.tick(orb_at, up, look.captions, state >= 2, accent);

            // Idle and listening need no more than 20 frames a second.
            let moving = up > 0.0 && up < 1.0;
            let wait = if moving || appearing || state >= 2 { 33 } else if up == 0.0 { 120 } else { 50 };
            thread::sleep(Duration::from_millis(wait));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surfacing_starts_under_and_ends_in_place() {
        assert_eq!((surfaced(0.0), surfaced(1.0)), (0.0, 1.0));
        assert!((0..=100).all(|i| surfaced(i as f32 / 100.0) < 1.05), "would clip the top");
    }

    /// Opens the real windows, so run it by hand with Dude stopped:
    /// `cargo test --release -- --ignored out_of_the_way`.
    #[test]
    #[ignore]
    fn orb_and_captions_get_out_of_the_way() {
        let visible = |class: &str| {
            let name: Vec<u16> = format!("{class}\0").encode_utf16().collect();
            unsafe { IsWindowVisible(FindWindowW(name.as_ptr(), null())) != 0 }
        };
        let both = || (visible("DudeCharacter"), visible("DudeCaptions"));
        show();
        awake(true);
        crate::captions::you("Can you see yourself?");
        thread::sleep(Duration::from_millis(1500));
        assert_eq!(both(), (true, true), "not shown to begin with");
        {
            let _away = out_of_sight();
            assert_eq!(both(), (false, false), "still on screen");
        }
        thread::sleep(Duration::from_millis(500));
        assert_eq!(both(), (true, true), "did not come back");
    }

    #[test]
    fn settings_stay_within_bounds() {
        let mut s = Settings::read("{\"size\": 9000, \"colour\": \"nonsense\"}");
        assert_eq!((s.size, s.colour.as_str(), s.captions), (LARGEST, "gold", true));
        for _ in 0..30 {
            s.change("smaller").unwrap();
        }
        assert_eq!(s.size, SMALLEST);
        s.change("next_colour").unwrap();
        assert_eq!(s.colour, "blue");
        assert!(s.change("sideways").is_err());
    }
}
