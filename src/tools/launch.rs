//! Opening apps, files and websites, and which of them need a "yes" first.

use std::{
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};

use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

use crate::{lang, system::wide};

/// The Start Menu shortcut of an installed app, such as "Google Chrome".
fn shortcut(name: &str) -> Option<PathBuf> {
    fn search(folder: &Path, name: &str) -> Option<PathBuf> {
        std::fs::read_dir(folder).ok()?.flatten().find_map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                return search(&path, name);
            }
            let matches = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
                && path.file_stem().is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(name));
            matches.then_some(path)
        })
    }
    ["ProgramData", "APPDATA"]
        .iter()
        .find_map(|var| search(&Path::new(&std::env::var_os(var)?).join(r"Microsoft\Windows\Start Menu\Programs"), name.trim()))
}

/// Whatever opens a command line, by the names people use for it.
fn is_terminal(name: &str) -> bool {
    ["terminal", "powershell", "command prompt", "cmd", "bash", "wsl", "ubuntu", "console"].iter().any(|t| name.contains(t))
}

/// Opening a web page or an installed app is harmless; a terminal or anything that could execute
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
    if !t.contains(['\\', '/', '.']) && shortcut(&t).is_some() {
        return is_terminal(&t) || t.contains("uninstall");
    }
    // Windows ignores trailing dots and spaces, so "x.bat." is still a script.
    let extension = Path::new(t.trim_end_matches(['.', ' '])).extension().and_then(|e| e.to_str());
    let safe = ["txt", "md", "pdf", "png", "jpg", "jpeg", "gif", "mp3", "mp4", "mkv", "wav", "docx", "xlsx", "pptx", "csv"];
    let apps = ["notepad", "calc", "mspaint", "explorer", "chrome", "msedge", "firefox", "code", "spotify"];
    match extension {
        Some(e) => !safe.contains(&e),
        None => !(apps.contains(&t.as_str()) || Path::new(&expand(&t)).is_dir()),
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
    let installed = (!target.contains(['\\', '/', ':', '.'])).then(|| shortcut(target)).flatten();
    let (verb, file) = (wide("open"), wide(&installed.map_or(target.to_string(), |p| p.display().to_string())));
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
        assert!(shortcut("Command Prompt").is_some(), "Windows has this one in its Start Menu");
        assert!(needs_confirmation("Command Prompt"));
        assert!(shortcut("no such application").is_none() && needs_confirmation("logoff"));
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
