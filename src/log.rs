//! What was heard and done, on screen and in `power.log`.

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
    }
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => { $crate::log::line(&format!($($arg)*)) };
}
