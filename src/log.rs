//! What was heard and done, on screen and in `power.log`; the conversation alone also goes to
//! `conversations/<date>.md`, to read and correct.

use std::io::Write;

use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};

pub fn now() -> SYSTEMTIME {
    unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    }
}

pub fn line(text: &str) {
    println!("{text}");
    if cfg!(test) {
        return;
    }
    let path = crate::config::root().join("power.log");
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let t = now();
        let _ = writeln!(file, "{:02}-{:02} {:02}:{:02}:{:02} {text}", t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
        if is_talk(text) {
            let folder = crate::config::root().join("conversations");
            let _ = std::fs::create_dir_all(&folder);
            let day = folder.join(format!("{}-{:02}-{:02}.md", t.wYear, t.wMonth, t.wDay));
            if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(day) {
                // Two spaces end a line in Markdown.
                let _ = writeln!(file, "{:02}:{:02}:{:02} {}  ", t.wHour, t.wMinute, t.wSecond, text.trim_start());
            }
        }
    }
}

/// What was said, what was done about it, and what went wrong; not the timings.
fn is_talk(text: &str) -> bool {
    ["you> ", "power> ", "answer: ", "  [", "  -> ", "  (memory", "(interrupted)", "(heard over", "(woken)", "error"]
        .iter()
        .any(|p| text.starts_with(p))
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => { $crate::log::line(&format!($($arg)*)) };
}
