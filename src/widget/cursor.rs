//! Power's own pointer: an arrow in its colour that glides to what it presses, so that the owner sees what it
//! does while their mouse stays where it is. Click-through, and left out of screenshots.

use std::{
    ptr::{null, null_mut},
    sync::{
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        OnceLock,
    },
    thread,
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{POINT, SIZE},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};

/// Half the window's side: the arrow's tip is in the middle.
const REACH: i32 = 48;
const GLIDE: f32 = 0.22; // seconds
const RIPPLE: f32 = 0.35;
const STAY: f32 = 0.9;

static TO: OnceLock<Sender<(i32, i32)>> = OnceLock::new();

/// Glide to a pixel and ripple there. Returns at once.
pub fn point(x: i32, y: i32) {
    let to = TO.get_or_init(|| {
        let (send, receive) = channel();
        thread::spawn(move || unsafe { run(receive) });
        send
    });
    let _ = to.send((x, y));
}

/// The arrow, tip at the origin.
const ARROW: [(f32, f32); 7] = [(0.0, 0.0), (0.0, 24.0), (6.0, 18.5), (10.5, 28.0), (15.0, 26.0), (10.5, 17.0), (18.0, 16.5)];

fn inside(x: f32, y: f32) -> bool {
    let mut odd = false;
    for i in 0..ARROW.len() {
        let ((ax, ay), (bx, by)) = (ARROW[i], ARROW[(i + 1) % ARROW.len()]);
        if (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax) {
            odd = !odd;
        }
    }
    odd
}

/// Premultiplied BGRA: a white-edged arrow and, while `ripple` is under 1, a ring growing from its tip.
fn draw(pixels: &mut [u8], colour: [u8; 3], ripple: f32) {
    let side = (REACH * 2) as usize;
    for (i, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((i % side) as f32 - REACH as f32 + 0.5, (i / side) as f32 - REACH as f32 + 0.5);
        let (rgb, alpha) = if inside(x, y) {
            let edge = [(-1.5, 0.0), (1.5, 0.0), (0.0, -1.5), (0.0, 1.5)].iter().any(|(dx, dy)| !inside(x + dx, y + dy));
            (if edge { [255, 255, 255] } else { colour }, 1.0)
        } else if ripple < 1.0 && ((x * x + y * y).sqrt() - (6.0 + ripple * 36.0)).abs() < 2.0 {
            (colour, 1.0 - ripple)
        } else {
            ([0, 0, 0], 0.0)
        };
        let of = |c: u8| (c as f32 * alpha) as u8;
        pixel.copy_from_slice(&[of(rgb[2]), of(rgb[1]), of(rgb[0]), (alpha * 255.0) as u8]);
    }
}

fn pump() {
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&message);
        }
    }
}

unsafe fn run(targets: Receiver<(i32, i32)>) {
    unsafe {
        let class: Vec<u16> = "Static\0".encode_utf16().collect();
        let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(style, class.as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), null_mut(), null());
        if hwnd.is_null() {
            return;
        }
        SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = REACH * 2;
        info.bmiHeader.biHeight = -REACH * 2;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        ReleaseDC(null_mut(), screen);
        if bitmap.is_null() {
            return;
        }
        SelectObject(dc, bitmap);
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, (REACH * REACH * 16) as usize);

        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        let mut next = None;
        loop {
            let (x, y) = match next.take() {
                Some(target) => target,
                None => match targets.recv_timeout(Duration::from_millis(200)) {
                    Ok(target) => target,
                    Err(RecvTimeoutError::Timeout) => {
                        pump();
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                },
            };
            let colour = super::orb_colour();
            let from = at;
            let started = Instant::now();
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            loop {
                let seconds = started.elapsed().as_secs_f32();
                if seconds > GLIDE + STAY {
                    break;
                }
                let t = 1.0 - (1.0 - (seconds / GLIDE).min(1.0)).powi(3); // quick away, gentle arrival
                at = POINT { x: from.x + ((x - from.x) as f32 * t) as i32, y: from.y + ((y - from.y) as f32 * t) as i32 };
                draw(pixels, colour, if seconds < GLIDE { 1.0 } else { (seconds - GLIDE) / RIPPLE });
                let corner = POINT { x: at.x - REACH, y: at.y - REACH };
                let size = SIZE { cx: REACH * 2, cy: REACH * 2 };
                let origin = POINT { x: 0, y: 0 };
                let blend =
                    BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                UpdateLayeredWindow(hwnd, null_mut(), &corner, &size, dc, &origin, 0, &blend, ULW_ALPHA);
                pump();
                if let Ok(target) = targets.try_recv() {
                    next = Some(target);
                    break;
                }
                thread::sleep(Duration::from_millis(15));
            }
            if next.is_none() {
                ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrow_points_from_its_tip() {
        assert!(inside(2.0, 8.0) && !inside(-1.0, 8.0) && !inside(16.0, 4.0));
        let mut pixels = vec![0u8; (REACH * REACH * 16) as usize];
        draw(&mut pixels, [255, 30, 20], 1.0);
        assert_eq!(pixels[..4], [0, 0, 0, 0]);
        assert!(pixels.as_chunks::<4>().0.iter().all(|p| p[3] >= p[0].max(p[1]).max(p[2])));
    }
}
