//! What was said, above the orb and in its colour, a word at a time. Clicks pass through.

use std::{
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicU32, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT, SIZE},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

/// How long the words stay once nothing is happening.
const STAY: Duration = Duration::from_secs(8);
/// Characters a second: the reply keeps pace with the voice, what was heard runs ahead.
const SPOKEN: f32 = 15.0;
const HEARD: f32 = 60.0;
/// Only the latest words are on screen, so a long reply scrolls.
const LONGEST: usize = 150;
const WIDEST: i32 = 420;
/// Smoke around the words, fading out to the edge.
const MARGIN: i32 = 22;

struct Words {
    you: String,
    reply: String,
    you_since: Option<Instant>,
    reply_since: Option<Instant>,
}

static WORDS: Mutex<Words> = Mutex::new(Words { you: String::new(), reply: String::new(), you_since: None, reply_since: None });

/// The owner said this; the old reply no longer belongs under it.
pub fn you(text: &str) {
    let mut words = WORDS.lock().unwrap();
    words.you = text.to_string();
    words.you_since = Some(Instant::now());
    words.reply.clear();
}

/// How far through the reply the audio is, in thousandths; NOT_KNOWN to go by the clock.
static PLAYED: AtomicU32 = AtomicU32::new(NOT_KNOWN);
const NOT_KNOWN: u32 = u32::MAX;

/// Told by the speaker as it plays. No lock: it is called from the audio thread.
pub fn progress(fraction: f32) {
    PLAYED.store((fraction.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
}

/// Cut off: keep only the words that were reached.
pub fn cut() {
    let mut words = WORDS.lock().unwrap();
    words.reply = revealed(&words.reply, budget(&words.reply, words.reply_since));
    words.reply_since = None;
}

/// A word takes its letters' time, and the voice rests at punctuation.
fn weight(word: &str) -> usize {
    word.chars().count() + 1 + if word.ends_with(['.', ',', '!', '?', ':', ';']) { 5 } else { 0 }
}

/// How much of the reply the voice has reached.
fn budget(reply: &str, since: Option<Instant>) -> usize {
    let Some(since) = since else { return usize::MAX };
    match PLAYED.load(Ordering::Relaxed) {
        NOT_KNOWN => (since.elapsed().as_secs_f32() * SPOKEN) as usize,
        played => reply.split_whitespace().map(weight).sum::<usize>() * played as usize / 1000,
    }
}

/// The voice has started on this.
pub fn reply(text: &str) {
    let mut words = WORDS.lock().unwrap();
    words.reply = text.to_string();
    words.reply_since = Some(Instant::now());
    PLAYED.store(NOT_KNOWN, Ordering::Relaxed);
}

/// The voice reached the end: nothing is left to hold back.
pub fn spoken() {
    WORDS.lock().unwrap().reply_since = None;
}

/// The words begun within `budget`, and only the latest of them.
fn revealed(text: &str, budget: usize) -> String {
    let mut shown: Vec<&str> = Vec::new();
    let mut used = 0;
    for word in text.split_whitespace() {
        if used > budget {
            break;
        }
        used += weight(word);
        shown.push(word);
    }
    let mut length = 0;
    let fits = shown.iter().rev().take_while(|w| {
        length += w.chars().count() + 1;
        length <= LONGEST
    });
    let first = shown.len() - fits.count().max(1).min(shown.len());
    let ellipsis = if first > 0 { "… " } else { "" };
    format!("{ellipsis}{}", shown[first..].join(" "))
}

pub struct Captions {
    window: HWND,
    drawn: Option<(String, String, [f32; 3])>,
    picture: Option<Picture>,
    since: Instant,
}

impl Captions {
    /// Only on the thread that handles the window's messages.
    pub unsafe fn new() -> Self {
        let class: Vec<u16> = "DudeCaptions\0".encode_utf16().collect();
        unsafe {
            let instance = GetModuleHandleW(null());
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(DefWindowProcW);
            wc.hInstance = instance;
            wc.lpszClassName = class.as_ptr();
            RegisterClassW(&wc);
            let window = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 1, 1,
                null_mut(), null_mut(), instance, null(),
            );
            Self { window, drawn: None, picture: None, since: Instant::now() }
        }
    }

    pub unsafe fn hide(&self) {
        unsafe {
            ShowWindow(self.window, SW_HIDE);
        }
    }

    /// Keep the words above the orb. `up` is how far it has surfaced, `busy` that Dude is still at it.
    /// True while words are still appearing.
    pub unsafe fn tick(&mut self, orb: RECT, up: f32, enabled: bool, busy: bool, accent: [f32; 3]) -> bool {
        let (you, reply, appearing) = {
            let words = WORDS.lock().unwrap();
            let heard = words.you_since.map_or(usize::MAX, |s| (s.elapsed().as_secs_f32() * HEARD) as usize);
            let you = revealed(&words.you, heard);
            let reply = revealed(&words.reply, budget(&words.reply, words.reply_since));
            let whole = |shown: &str, all: &str| all.split_whitespace().last().is_none_or(|w| shown.ends_with(w));
            let appearing = !whole(&you, &words.you) || !whole(&reply, &words.reply);
            (you, reply, appearing)
        };
        let now = (you, reply, accent);
        unsafe {
            let mut area: RECT = std::mem::zeroed();
            SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut _ as _, 0);
            if self.drawn.as_ref() != Some(&now) {
                self.picture = picture(&now.0, &now.1, accent, WIDEST.min(area.right - area.left));
                self.drawn = Some(now);
                self.since = Instant::now();
            }
            if busy || appearing {
                self.since = Instant::now();
            }
            let Some(picture) = self.picture.as_ref().filter(|_| enabled && up > 0.0 && self.since.elapsed() < STAY) else {
                ShowWindow(self.window, SW_HIDE);
                return appearing;
            };
            // Centred over the orb and kept on screen; below it when there is no room above.
            let size = picture.size;
            let x = ((orb.left + orb.right - size.cx) / 2).clamp(area.left, (area.right - size.cx).max(area.left));
            let above = orb.top - size.cy + MARGIN / 2;
            let position = POINT { x, y: if above >= area.top { above } else { orb.bottom - MARGIN / 2 } };
            let origin = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (up.min(1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(self.window, null_mut(), &position, &size, picture.dc, &origin, 0, &blend, ULW_ALPHA);
            ShowWindow(self.window, SW_SHOWNOACTIVATE);
        }
        appearing
    }
}

struct Picture {
    dc: HDC,
    bitmap: HBITMAP,
    fonts: Vec<HFONT>,
    #[cfg_attr(not(test), allow(dead_code))]
    bits: *mut u8,
    size: SIZE,
}

#[cfg(test)]
impl Picture {
    fn pixels(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, (self.size.cx * self.size.cy * 4) as usize) }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.dc);
            DeleteObject(self.bitmap);
            self.fonts.iter().for_each(|f| {
                DeleteObject(*f);
            });
        }
    }
}

/// Premultiplied BGRA: soft smoke, the owner's words small and pale, Dude's in the orb's colour,
/// and a thin line of light underneath pointing down to it.
fn picture(you: &str, reply: &str, accent: [f32; 3], widest: i32) -> Option<Picture> {
    let pale = accent.map(|c| c * 0.35 + 0.65);
    let lines: Vec<(Vec<u16>, i32, [f32; 3])> = [(you, 16, pale.map(|c| c * 0.85)), (reply, 21, accent.map(|c| c * 0.8 + 0.2))]
        .into_iter()
        .filter(|(text, ..)| !text.is_empty())
        .map(|(text, height, colour)| (text.encode_utf16().collect(), height, colour))
        .collect();
    if lines.is_empty() {
        return None;
    }
    let face: Vec<u16> = "Segoe UI Semibold\0".encode_utf16().collect();
    let flags = DT_CENTER | DT_WORDBREAK | DT_NOPREFIX;
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let fonts: Vec<HFONT> = lines
            .iter()
            .map(|(_, height, _)| CreateFontW(-height, 0, 0, 0, FW_SEMIBOLD as i32, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, ANTIALIASED_QUALITY as u32, 0, face.as_ptr()))
            .collect();
        let room = widest - MARGIN * 2;
        let measured: Vec<RECT> = lines
            .iter()
            .zip(&fonts)
            .map(|((text, ..), font)| {
                SelectObject(dc, *font);
                let mut r = RECT { left: 0, top: 0, right: room, bottom: 0 };
                DrawTextW(dc, text.as_ptr(), text.len() as i32, &mut r, flags | DT_CALCRECT);
                r
            })
            .collect();
        let width = measured.iter().map(|r| r.right).max()?.clamp(120, room) + MARGIN * 2;
        let height = measured.iter().map(|r| r.bottom).sum::<i32>() + MARGIN * 2 + 6 * (lines.len() as i32 - 1) + 8;

        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() {
            DeleteDC(dc);
            fonts.iter().for_each(|f| {
                DeleteObject(*f);
            });
            return None;
        }
        SelectObject(dc, bitmap);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x00FF_FFFF);

        // White on black first: how white a pixel is says how much text covers it.
        let mut bands = Vec::new();
        let mut top = MARGIN;
        for (((text, _, colour), size), font) in lines.iter().zip(&measured).zip(&fonts) {
            SelectObject(dc, *font);
            let mut r = RECT { left: MARGIN, top, right: width - MARGIN, bottom: top + size.bottom };
            DrawTextW(dc, text.as_ptr(), text.len() as i32, &mut r, flags);
            top += size.bottom + 6;
            bands.push((top - 3, *colour));
        }
        GdiFlush();
        let line = top + 2;
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, (width * height * 4) as usize);
        let soft = MARGIN as f32;
        for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i as i32 % width) as f32 + 0.5, (i as i32 / width) as f32 + 0.5);
            let mut cover = p[1] as f32 / 255.0;
            let mut colour = bands.iter().find(|(end, _)| (y as i32) < *end).map_or(accent, |b| b.1);
            // The line: brightest in the middle, gone at the ends.
            let across = (1.0 - ((x - width as f32 / 2.0) / (width as f32 * 0.38)).powi(2)).max(0.0);
            let glow = across * (1.0 - (y - line as f32).abs() / 2.5).max(0.0);
            if glow > cover {
                (cover, colour) = (glow, accent);
            }
            // Smoke that thins out smoothly toward every edge.
            let edge = |d: f32| (d / soft).clamp(0.0, 1.0);
            let (ex, ey) = (edge(x.min(width as f32 - x)), edge(y.min(height as f32 - y)));
            let smoke = 0.80 * (ex * ex * (3.0 - 2.0 * ex)) * (ey * ey * (3.0 - 2.0 * ey));
            let alpha = cover + smoke * (1.0 - cover);
            for (channel, value) in [colour[2], colour[1], colour[0]].into_iter().enumerate() {
                p[channel] = (value * cover * 255.0).min(alpha * 255.0) as u8;
            }
            p[3] = (alpha * 255.0) as u8;
        }
        Some(Picture { dc, bitmap, fonts, bits: bits as *mut u8, size: SIZE { cx: width, cy: height } })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_appear_one_after_another_and_scroll() {
        let text = "one two three four five";
        assert_eq!(revealed(text, 0), "one");
        assert_eq!(revealed(text, 9), "one two three");
        assert_eq!(revealed(text, usize::MAX), text);
        // Halfway through the audio is halfway through the words, and a cut keeps only those.
        reply(text);
        progress(0.5);
        cut();
        assert_eq!(WORDS.lock().unwrap().reply, "one two three");
        let long = revealed(&"word ".repeat(100), usize::MAX);
        assert!(long.starts_with("… word") && long.chars().count() <= LONGEST + 2);
        assert_eq!(revealed("", usize::MAX), "");
    }

    /// Also writes a sample to `%TEMP%\dude-captions.png`, over black and over white.
    #[test]
    fn a_long_caption_wraps_inside_the_box() {
        let drawn = picture("Open the first video about getting rich at twenty.", "Opened the first one, \"How To Actually Get Rich In Your 20s\" by Alex Hormozi.", [1.0, 0.92, 0.5], WIDEST).unwrap();
        let (w, h) = (drawn.size.cx as usize, drawn.size.cy as usize);
        assert!(w <= WIDEST as usize && h > 100);
        assert!(drawn.pixels().chunks(4).any(|p| p[2] > 200), "no text");
        assert!(drawn.pixels().chunks(4).all(|p| p[..3].iter().all(|&c| c <= p[3])), "not premultiplied");
        assert!(picture("", "", [1.0; 3], WIDEST).is_none());

        let mut sheet = vec![0u8; w * 2 * h * 3];
        for (side, under) in [(0, 10u32), (1, 235)] {
            for (i, p) in drawn.pixels().chunks(4).enumerate() {
                let at = ((i / w) * w * 2 + side * w + i % w) * 3;
                for c in 0..3 {
                    sheet[at + c] = p[2 - c].saturating_add((under * (255 - p[3] as u32) / 255) as u8);
                }
            }
        }
        let file = std::fs::File::create(std::env::temp_dir().join("dude-captions.png")).unwrap();
        let mut encoder = png::Encoder::new(file, (w * 2) as u32, h as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.write_header().unwrap().write_image_data(&sheet).unwrap();
    }
}
