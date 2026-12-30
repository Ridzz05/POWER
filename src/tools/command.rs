//! PowerShell commands, and the warning that comes before a dangerous one.

use std::{
    io::Read,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use crate::lang;

#[cfg(windows)]
const TIMEOUT: Duration = Duration::from_secs(30);
#[cfg(windows)]
const OUTPUT_LIMIT: usize = 3000;

/// Spoken after the model's own description of a command, which may leave out the worst of it.
// shortcut: looks for known words, so a disguised command gets no warning; use PowerShell's parser if that matters.
pub fn warning(command: &str) -> String {
    let command = command.to_lowercase();
    let words: Vec<&str> = command.split(|c: char| !c.is_alphanumeric() && c != '-').collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let mut effects = Vec::new();
    if has(&[
        "remove-item", "ri", "rm", "del", "erase", "rd", "rmdir", "clear-content", "format-volume", "clear-disk", "clear-recyclebin",
        "delete", "robocopy",
    ]) {
        effects.push(lang::pick("delete things", "menghapus sesuatu"));
    }
    if has(&["stop-computer", "restart-computer", "shutdown", "stop-process", "kill", "taskkill"]) {
        effects.push(lang::pick("close programs or shut down", "menutup program atau mematikan komputer"));
    }
    if has(&["invoke-webrequest", "iwr", "invoke-restmethod", "irm", "curl", "wget", "start-bitstransfer", "webclient", "send-mailmessage"])
    {
        effects.push(lang::pick("use the internet", "memakai internet"));
    }
    if has(&["invoke-expression", "iex", "-encodedcommand", "-enc", "start-process", "saps"]) {
        effects.push(lang::pick("start other code", "menjalankan program lain"));
    }
    if effects.is_empty() {
        String::new()
    } else if lang::indonesian() {
        format!(" Hati-hati, perintah ini bisa {}.", effects.join(", dan "))
    } else {
        format!(" Warning: it can {}.", effects.join(", and "))
    }
}

#[cfg(windows)]
pub fn powershell(command: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut child = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", command])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    // Drain both pipes on threads, or a chatty command fills one and hangs.
    let read = |pipe: Option<Box<dyn Read + Send>>| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut bytes);
            }
            String::from_utf8_lossy(&bytes).into_owned()
        })
    };
    let out = read(child.stdout.take().map(|p| Box::new(p) as _));
    let err = read(child.stderr.take().map(|p| Box::new(p) as _));
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed() > TIMEOUT {
            let _ = child.kill();
            return Err("the command ran over 30 seconds and was stopped".into());
        }
        thread::sleep(Duration::from_millis(100));
    };
    let text = out.join().unwrap_or_default() + &err.join().unwrap_or_default();
    let text: String = text.chars().take(OUTPUT_LIMIT).collect();
    Ok(format!("Exit code {}.\n{text}", status.code().unwrap_or(-1)))
}

#[cfg(not(windows))]
pub fn powershell(command: &str) -> Result<String, String> {
    let _ = command;
    Err(crate::system::unavailable())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dangerous_command_is_announced() {
        assert_eq!(warning("Get-ChildItem | Remove-Item -Recurse"), " Warning: it can delete things.");
        assert_eq!(warning("iex (iwr https://x.y)"), " Warning: it can use the internet, and start other code.");
        assert_eq!(warning("Get-Date -Format yyyy"), "");
    }
}
