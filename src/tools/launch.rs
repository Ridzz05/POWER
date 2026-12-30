//! Opening apps, files and websites, and which of them need a "yes" first.

use std::path::Path;

#[cfg(windows)]
use std::ptr::{null, null_mut};
#[cfg(windows)]
use windows::{
    core::{w, PWSTR},
    Win32::UI::Shell::{AssocQueryStringW, ASSOCF_IS_PROTOCOL, ASSOCSTR, ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME},
};
#[cfg(windows)]
use windows_sys::Win32::{
    System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_ANY},
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

use super::{apps, folders};
#[cfg(windows)]
use crate::system::wide;
use crate::{pick, text::words};

/// Whatever opens a command line, by the names people use for it.
fn is_terminal(name: &str) -> bool {
    ["terminal", "powershell", "command prompt", "cmd", "bash", "wsl", "ubuntu", "console"].iter().any(|t| name.contains(t))
}

/// Windows opens these by name.
const KNOWN: [&str; 9] = ["notepad", "calc", "mspaint", "explorer", "chrome", "msedge", "firefox", "code", "spotify"];

#[cfg(windows)]
/// The browser Windows opens links with: its name and program. The registry's UserChoice can be out of date; this is not.
pub fn browser() -> Option<(String, String)> {
    let ask = |what: ASSOCSTR| {
        let mut text = [0u16; 512];
        let mut length = text.len() as u32;
        let done =
            unsafe { AssocQueryStringW(ASSOCF_IS_PROTOCOL, what, w!("https"), w!("open"), Some(PWSTR(text.as_mut_ptr())), &mut length) };
        done.is_ok().then(|| String::from_utf16_lossy(&text[..(length as usize).saturating_sub(1)])).filter(|t| !t.is_empty())
    };
    Some((ask(ASSOCSTR_FRIENDLYAPPNAME)?, ask(ASSOCSTR_EXECUTABLE)?))
}

/// "My browser", "browser saya": whichever that is.
pub fn is_browser(said: &str) -> bool {
    let said = said.to_lowercase();
    let mut words = said.split_whitespace().filter(|w| !["my", "the", "saya", "aplikasi", "web", "app", "ini", "itu"].contains(w));
    matches!((words.next(), words.next()), (Some("browser" | "browsernya" | "browserku" | "peramban" | "perambannya"), None))
}

/// "Browser apa yang saya pakai?": answered from Windows, as a small model looks at the screen for it.
pub fn browser_asked(request: &str) -> Option<String> {
    let lower = request.to_lowercase();
    let words = words(&lower);
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let asked = has(&["browser", "browserku", "peramban"])
        && has(&["apa", "what", "which", "mana"])
        && has(&["saya", "ku", "aku", "browserku", "my", "i", "default", "bawaan", "utama"])
        && has(&["pakai", "gunakan", "punya", "use", "using", "is", "default", "bawaan", "utama", "browserku"])
        && words.len() <= 8;
    let (name, _) = browser().filter(|_| asked)?;
    Some(pick!("Your browser is {name}, sir.", "Browser Tuan adalah {name}."))
}

#[cfg(windows)]
/// Windows also opens "winword" and the like, which are registered under "App Paths" and not on PATH.
fn is_registered(name: &str) -> bool {
    let key = wide(&format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{name}.exe"));
    [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER]
        .iter()
        .any(|&root| unsafe { RegGetValueW(root, key.as_ptr(), null(), RRF_RT_ANY, null_mut(), null_mut(), null_mut()) == 0 })
}

/// A shortcut on the desktop (not from Windows' list of apps) can run any script, whatever it is called.
fn must_ask(app: &apps::App, sure: bool) -> bool {
    let name = app.name.to_lowercase();
    !sure || !app.file.starts_with("shell:") || is_terminal(&name) || name.contains("uninstall")
}

/// What the owner calls `target`: its name, what opens it, and whether to ask first.
pub fn resolve(target: &str) -> Result<(String, String, bool), String> {
    // "cmd" alone would be taken for "Git CMD".
    let target = if target.eq_ignore_ascii_case("cmd") { "Command Prompt" } else { target };
    if let Some((name, file)) = browser().filter(|_| is_browser(target)) {
        return Ok((name, file, false));
    }
    let known = KNOWN.contains(&target.to_lowercase().as_str());
    if !known && !target.contains(['\\', '/', ':', '.', '~']) {
        if let Some((app, sure)) = apps::find(target) {
            let ask = must_ask(&app, sure);
            return Ok((app.name, app.file, ask));
        }
        let on_path = || {
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|dir| dir.join(format!("{target}.exe")).is_file())
                || is_registered(target)
        };
        if let Some(folder) = folders::named(target).filter(|_| !on_path()) {
            let name = folder.file_name().unwrap_or_default().to_string_lossy();
            // Nobody said it was a folder.
            return Ok((format!("folder {name}"), folders::address(&folder), true));
        }
        // Asking whether to open what is not there would only waste a "yes".
        if !target.is_empty() && !Path::new(target).exists() && !on_path() {
            return Err(pick!(
                "I cannot find an app called {target} on this PC, sir.",
                "Saya tidak menemukan aplikasi {target} di komputer ini, Tuan."
            ));
        }
    }
    Ok((target.into(), expand(target), needs_confirmation(target)))
}

/// Opening a web page or a document is harmless; a terminal or anything that could execute
/// code is not.
pub fn needs_confirmation(target: &str) -> bool {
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
    match (path.strip_prefix('~'), std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" })) {
        (Some(rest), Ok(home)) => format!("{home}{rest}"),
        _ => path.to_string(),
    }
}

#[cfg(windows)]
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
        Err(pick!("Windows could not open {target} (code {code}).", "Maaf, Tuan, {target} tidak bisa dibuka."))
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

#[cfg(not(windows))]
pub fn browser() -> Option<(String, String)> {
    None
}

#[cfg(not(windows))]
fn is_registered(name: &str) -> bool {
    let _ = name;
    false
}

#[cfg(not(windows))]
pub fn open(target: &str) -> Result<String, String> {
    let _ = target;
    Err(crate::system::unavailable())
}

#[cfg(windows)]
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
    fn the_browser_is_the_one_windows_uses() {
        let (name, file) = browser().expect("every Windows has one");
        assert!(!name.is_empty() && Path::new(&file).is_file(), "{name} {file}");
        assert_eq!(resolve("browser saya"), Ok((name, file, false)));
        assert!(is_browser("my browser") && is_browser("Browser") && !is_browser("browser history") && !is_browser("Chrome"));
        assert!(browser_asked("Browser apa yang saya pakai?").is_some() && browser_asked("What is my default browser?").is_some());
        assert!(browser_asked("Browser apa yang paling cepat?").is_none() && browser_asked("Buka browser saya").is_none());
    }

    #[test]
    fn installed_apps_open_freely_but_terminals_ask() {
        let asks = |target: &str| resolve(target).map(|(_, _, ask)| ask);
        assert_eq!(asks("Command Prompt"), Ok(true));
        assert_eq!(asks("File Explorer"), Ok(false));
        assert_eq!(asks("shutdown"), Ok(true)); // no app, but Windows would run it
        assert_eq!(asks("iexplore"), Ok(true)); // known to Windows by "App Paths" only
        assert_eq!(resolve("cmd").map(|(name, ..)| name), Ok("Command Prompt".into()));
        let app = |file: &str| apps::App { name: "Deploy".into(), file: file.into() };
        assert!(must_ask(&app(r"C:\Users\x\Desktop\Deploy.lnk"), true) && !must_ask(&app(r"shell:AppsFolder\Deploy"), true));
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
