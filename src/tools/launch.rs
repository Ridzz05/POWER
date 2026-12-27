//! Opening apps, files and websites, and which of them need a "yes" first.

use std::{
    path::Path,
    ptr::{null, null_mut},
};

use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

use super::apps;
use crate::{lang, system::wide};

/// Whatever opens a command line, by the names people use for it.
fn is_terminal(name: &str) -> bool {
    ["terminal", "powershell", "command prompt", "cmd", "bash", "wsl", "ubuntu", "console"].iter().any(|t| name.contains(t))
}

/// Windows opens these by name.
const KNOWN: [&str; 9] = ["notepad", "calc", "mspaint", "explorer", "chrome", "msedge", "firefox", "code", "spotify"];

/// What the owner calls `target`: its name, what opens it, and whether to ask first.
pub fn resolve(target: &str) -> Result<(String, String, bool), String> {
    let known = KNOWN.contains(&target.to_lowercase().as_str());
    if !known && !target.contains(['\\', '/', ':', '.', '~']) {
        if let Some((app, sure)) = apps::find(target) {
            let name = app.name.to_lowercase();
            let ask = !sure || is_terminal(&name) || name.contains("uninstall");
            return Ok((app.name, app.file, ask));
        }
        let on_path = || std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|dir| dir.join(format!("{target}.exe")).is_file());
        // Asking whether to open what is not there would only waste a "yes".
        if !target.is_empty() && !Path::new(target).exists() && !on_path() {
            return Err(if lang::indonesian() {
                format!("Saya tidak menemukan aplikasi {target} di komputer ini, Tuan.")
            } else {
                format!("I cannot find an app called {target} on this PC, sir.")
            });
        }
    }
    Ok((target.into(), expand(target), needs_confirmation(target)))
}

/// Opening a web page or a document is harmless; a terminal or anything that could execute
/// code is not.
fn needs_confirmation(target: &str) -> bool {
    let t = target.trim().to_lowercase();
    if t.starts_with("https://") || t.starts_with("http://") {
        return false;
    }
    // Other URL schemes ("ms-settings:", "file:") can do anything. "c:\" is a drive, not a scheme.
    if t.find(':').is_some_and(|i| i != 1) || t.starts_with(r"\\") {
        return true;
    }
    // Windows ignores trailing dots and spaces, so "x.bat." is still a script.
    let extension = Path::new(t.trim_end_matches(['.', ' '])).extension().and_then(|e| e.to_str());
    let safe = ["txt", "md", "pdf", "png", "jpg", "jpeg", "gif", "mp3", "mp4", "mkv", "wav", "docx", "xlsx", "pptx", "csv"];
    match extension {
        Some(e) => !safe.contains(&e),
        None => !(KNOWN.contains(&t.as_str()) || Path::new(&expand(&t)).is_dir()),
    }
}

/// "youtube.com" is a website, though Windows would take it for a program.
pub fn web_address(target: &str) -> String {
    let host = target.split('/').next().unwrap_or_default().to_lowercase();
    let known = ["com", "id", "org", "net", "io", "dev", "ai", "co", "tv", "app", "edu", "gov"];
    let is_web = host.rsplit_once('.').is_some_and(|(name, end)| !name.is_empty() && known.contains(&end))
        && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'));
    if is_web {
        format!("https://{target}")
    } else {
        target.into()
    }
}

pub fn expand(path: &str) -> String {
    match (path.strip_prefix('~'), std::env::var("USERPROFILE")) {
        (Some(rest), Ok(home)) => format!("{home}{rest}"),
        _ => path.to_string(),
    }
}

/// ShellExecute, not `cmd /c start`: nothing in the target is ever read as a shell command.
pub fn open(target: &str) -> Result<String, String> {
    if target.is_empty() {
        return Err("nothing to open".into());
    }
    let (verb, file) = (wide("open"), wide(target));
    let code = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), file.as_ptr(), null(), null(), SW_SHOWNORMAL) } as isize;
    if code > 32 {
        Ok(format!("Opened {target}."))
    } else {
        Err(if lang::indonesian() {
            format!("Maaf, Tuan, {target} tidak bisa dibuka.")
        } else {
            format!("Windows could not open {target} (code {code}).")
        })
    }
}

pub fn encode(query: &str) -> String {
    query
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_web_address_is_a_website() {
        assert_eq!(web_address("youtube.com"), "https://youtube.com");
        assert_eq!(web_address("www.tokopedia.co.id/cart"), "https://www.tokopedia.co.id/cart");
        for other in ["notepad", "report.pdf", r"C:\tools\format.com", "https://x.com", "setup.exe", r"..\run.com", ".com"] {
            assert_eq!(web_address(other), other);
        }
    }

    #[test]
    fn installed_apps_open_freely_but_terminals_ask() {
        let asks = |target: &str| resolve(target).map(|(_, _, ask)| ask);
        assert_eq!(asks("Command Prompt"), Ok(true));
        assert_eq!(asks("File Explorer"), Ok(false));
        assert_eq!(asks("shutdown"), Ok(true)); // no app, but Windows would run it
        assert!(asks("no such application").is_err());
    }

    #[test]
    fn code_is_never_opened_without_asking() {
        for risky in
            [r"C:\x\a.exe", r"C:\x\a.bat.", "run.ps1", "ms-settings:", "file:///c:/a.exe", r"\\server\share\a.txt", "cmd", "powershell"]
        {
            assert!(needs_confirmation(risky), "{risky}");
        }
        for fine in ["https://youtube.com", "notepad", r"C:\notes\a.txt", r"C:\"] {
            assert!(!needs_confirmation(fine), "{fine}");
        }
    }
}
