//! What was heard and done, on screen and in `power.log`; the conversation alone also goes to
//! `conversations/<date>.md`, to read and correct.

use std::{io::Write, path::Path};

#[cfg(unix)]
use crate::wintime::{GetLocalTime, SYSTEMTIME};
#[cfg(windows)]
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

/// About a month of daily use.
const LONGEST: usize = 1 << 20;

/// Called when Power starts: `power.log` keeps its newest half once it is longer than 1 MB.
pub fn trim() {
    let path = crate::config::root().join("power.log");
    if let Err(e) = shorten(&path, LONGEST) {
        line(&format!("error: power.log not shortened: {e}"));
    }
}

fn shorten(path: &Path, longest: usize) -> std::io::Result<()> {
    if std::fs::metadata(path).map_or(0, |m| m.len()) <= longest as u64 {
        return Ok(());
    }
    let all = std::fs::read(path)?;
    let from = all.len() - longest / 2;
    let line = all[from..].iter().position(|b| *b == b'\n').map_or(from, |end| from + end + 1);
    // Written beside it first: a full disk must not cost the whole log.
    let new = path.with_extension("log.new");
    std::fs::write(&new, &all[line..])?;
    std::fs::rename(new, path)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_log_keeps_its_newest_whole_lines() {
        let path = std::env::temp_dir().join(format!("power-trim-{}.log", std::process::id()));
        let lines: String = (0..100).map(|i| format!("line {i:03}\n")).collect();
        std::fs::write(&path, &lines).unwrap();
        shorten(&path, 2000).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), lines, "short enough");
        shorten(&path, 200).unwrap();
        let kept = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(kept.starts_with("line 0") && kept.ends_with("line 099\n") && kept.len() <= 100, "{kept}");
    }
}
