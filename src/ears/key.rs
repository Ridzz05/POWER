//! Hold a key to talk: what is said meanwhile is for Power, without "hey Power".

use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(windows)]
use std::{ptr::null_mut, thread, time::Duration};

#[cfg(windows)]
use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

use crate::log;
#[cfg(windows)]
use crate::screen;

static HELD: AtomicBool = AtomicBool::new(false);

pub fn held() -> bool {
    HELD.load(Ordering::Relaxed)
}

#[cfg(windows)]
/// Watch for the keys in `POWER_TALK_KEY`; without that setting nothing changes.
pub fn watch() {
    let wanted = std::env::var("POWER_TALK_KEY").unwrap_or_default();
    if wanted.trim().is_empty() {
        return;
    }
    let Some((modifiers, key)) = parse(&wanted) else {
        return log!("error: POWER_TALK_KEY={wanted} is not a key to hold, such as ctrl+space or f9");
    };
    thread::spawn(move || unsafe {
        // Registered, the keys no longer reach the app in front.
        if RegisterHotKey(null_mut(), 1, modifiers | MOD_NOREPEAT, key.into()) == 0 {
            return log!("error: another program already uses {wanted}, so it cannot be held to talk");
        }
        log!("hold {wanted} to talk");
        let down = |key: u16| GetAsyncKeyState(key.into()) < 0;
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if message.message != WM_HOTKEY {
                continue;
            }
            HELD.store(true, Ordering::Relaxed);
            while down(key) {
                thread::sleep(Duration::from_millis(10));
            }
            // Letting go is not the owner being busy at the keyboard: Power may use it at once.
            screen::ours();
            thread::sleep(Duration::from_millis(150)); // the last word is still on its way from the microphone
            HELD.store(false, Ordering::Relaxed);
            while [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].into_iter().any(down) {
                thread::sleep(Duration::from_millis(10));
            }
            screen::ours();
        }
    });
}

#[cfg(windows)]
/// "Ctrl+Space", "F9": the modifiers and the key. Without a modifier only F1 to F24, as others are needed for typing.
fn parse(keys: &str) -> Option<(HOT_KEY_MODIFIERS, u16)> {
    let keys = keys.to_lowercase();
    let mut parts: Vec<&str> = keys.split('+').map(str::trim).collect();
    let last = parts.pop()?;
    let mut modifiers = 0;
    for part in parts {
        modifiers |= match part {
            "ctrl" | "control" => MOD_CONTROL,
            "alt" => MOD_ALT,
            "shift" => MOD_SHIFT,
            "win" | "windows" => MOD_WIN,
            _ => return None,
        };
    }
    if let Some(n) = last.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=24).contains(n)) {
        return Some((modifiers, VK_F1 + n - 1));
    }
    let key = match last.as_bytes() {
        b"space" => VK_SPACE,
        [one] if one.is_ascii_alphanumeric() => one.to_ascii_uppercase().into(),
        _ => return None,
    };
    // Shift alone still types a letter.
    (modifiers & !MOD_SHIFT != 0).then_some((modifiers, key))
}

#[cfg(not(windows))]
pub fn watch() {
    if std::env::var("POWER_TALK_KEY").is_ok_and(|keys| !keys.trim().is_empty()) {
        log!("error: {}", crate::system::unavailable());
    }
}

#[cfg(windows)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_keys_that_are_not_typed_can_be_held() {
        assert_eq!(parse("Ctrl + Space"), Some((MOD_CONTROL, VK_SPACE)));
        assert_eq!(parse("f9"), Some((0, VK_F9)));
        assert_eq!(parse("ctrl+alt+t"), Some((MOD_CONTROL | MOD_ALT, b'T'.into())));
        for not in ["", "space", "a", "shift+a", "f25", "f0", "ctrl+", "ctrl", "hyper+a"] {
            assert_eq!(parse(not), None, "{not}");
        }
    }

    /// Presses F24, which keyboards do not have.
    #[test]
    #[ignore = "presses a key"]
    fn a_held_key_is_noticed_until_it_is_let_go() {
        std::env::set_var("POWER_TALK_KEY", "f24");
        watch();
        thread::sleep(Duration::from_millis(300));
        let mut seen = Vec::new();
        for _ in 0..5 {
            unsafe { keybd_event(VK_F24 as u8, 0, 0, 0) };
            thread::sleep(Duration::from_millis(200));
            seen.push(held());
            unsafe { keybd_event(VK_F24 as u8, 0, KEYEVENTF_KEYUP, 0) };
            thread::sleep(Duration::from_millis(300));
            seen.push(held());
        }
        assert_eq!(seen, [true, false].repeat(5));
    }
}
