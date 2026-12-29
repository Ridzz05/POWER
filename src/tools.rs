//! What Power can do on this PC when the model, or the owner, asks for it.

pub mod answers;
mod apps;
mod chance;
mod command;
mod device;
mod folders;
mod launch;
mod specs;
mod web;

use std::thread;

use serde_json::Value;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VK_END, VK_HOME, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
    VK_NEXT, VK_PRIOR, VK_VOLUME_DOWN, VK_VOLUME_UP,
};

use self::{
    command::{powershell, warning},
    launch::{expand, open, resolve, web_address},
};
pub use self::{
    launch::{browser, browser_asked, encode, is_browser},
    specs::specs,
    web::{city, search, weather_wanted},
};
use crate::{lang, log, reminders, screen};

/// Keys that may be pressed several times for one request. Not Enter: each one may send something.
pub const REPEATABLE: [&str; 6] = ["back", "next_tab", "previous_tab", "reopen_tab", "zoom_in", "zoom_out"];

fn repeat(times: u64, mut act: impl FnMut() -> Result<String, String>) -> Result<String, String> {
    for _ in 1..times.min(10) {
        act()?;
        thread::sleep(std::time::Duration::from_millis(150)); // for the window to follow
    }
    act()
}

/// Runs one tool. The model is told of a failure in words, after "Failed: ".
pub fn run(name: &str, args: &Value, confirm: &mut dyn FnMut(&str) -> bool) -> String {
    let arg = |key: &str| args[key].as_str().unwrap_or_default().trim().to_string();
    let times = args["times"].as_u64().unwrap_or(1);
    let result = match name {
        "open" => resolve(&web_address(&arg("target"))).and_then(|(name, file, ask)| {
            let question = if lang::indonesian() { format!("Boleh saya buka {name}?") } else { format!("Should I open {name}?") };
            if ask && !confirm(&question) {
                return Err(refused());
            }
            open(&file).map(|_| format!("Opened {name}."))
        }),
        "open_folder" | "open_file" => folders::open(args, confirm),
        "close_app" => screen::close_app(&app_called(&arg("app"))),
        "close_all_but" => {
            let keep: Vec<String> = args["keep"].as_array().into_iter().flatten().filter_map(Value::as_str).map(app_called).collect();
            screen::close_all_but(&keep, confirm)
        }
        "screenshot" => screen::take_picture(),
        "lock" => device::lock(),
        "arrange" => screen::arrange(&arg("how"), &app_called(&arg("app"))),
        "switch_to" => screen::switch_to(&app_called(&arg("app"))),
        // By keys: finding and clicking each tab took some five seconds a tab.
        "close_other_tabs" if !browser_in_front() => {
            Err(lang::pick("the window in front is not a browser, sir", "jendela di depan bukan browser, Tuan").into())
        }
        "close_other_tabs" => close_others(
            || screen::front().0,
            |key| {
                screen::press(key)?;
                thread::sleep(std::time::Duration::from_millis(150)); // for the browser to show it
                Ok(())
            },
        )
        .map(|closed| format!("Closed {closed} other tabs.")),
        "close_tabs" if arg("which") != "list" && !may_close_tab(confirm) => Err(refused()),
        "close_tabs" => close_numbered(&arg("which"), screen::tabs, screen::select_tab_at, || {
            thread::sleep(std::time::Duration::from_millis(150)); // for the browser to show it
            screen::press("close_tab")?;
            thread::sleep(std::time::Duration::from_millis(150));
            Ok(())
        }),
        "close_tab" if !may_close_tab(confirm) => Err(refused()),
        "close_tab" => match screen::select_tab(&arg("title")) {
            Ok(true) => {
                thread::sleep(std::time::Duration::from_millis(150)); // for the browser to show it
                screen::press("close_tab").map(|_| "Closed the tab.".into())
            }
            Ok(false) if lang::indonesian() => {
                Err(format!("Saya tidak menemukan satu tab bernama {} di jendela depan, Tuan.", arg("title")))
            }
            Ok(false) => Err(format!("I did not find one tab called {} in the front window, sir.", arg("title"))),
            Err(e) => Err(e),
        },
        // Power's own page, or else the settings of Windows.
        "close_settings" => {
            if crate::panel::close() {
                Ok("Closed my settings.".into())
            } else {
                screen::close_app("Settings")
            }
        }
        "language" => {
            crate::widget::apply(&serde_json::json!({"language": arg("to")}));
            Ok("Changed the language of the labels.".into())
        }
        "web_search" => open(&format!("https://www.google.com/search?q={}", encode(&arg("query")))),
        "volume" => device::set_volume(args["percent"].as_u64().unwrap_or_default() as u32),
        "volume_by" => device::step_volume(args["step"].as_i64().unwrap_or_default() as i32),
        "app_volume" => {
            let app = app_called(&arg("app"));
            match args["mute"].as_bool() {
                Some(mute) => device::mute_app(&app, mute),
                None => device::set_app_volume(
                    &app,
                    args["percent"].as_u64().map(|p| p as u32),
                    args["step"].as_i64().unwrap_or_default() as i32,
                ),
            }
        }
        "brightness" => {
            device::set_brightness(args["percent"].as_u64().map(|p| p as u32), args["step"].as_i64().unwrap_or_default() as i32)
        }
        "media" => media(&arg("action")),
        "play" => web::play(&arg("what")),
        "weather" => web::weather(&arg("place"), &arg("day")),
        "scroll" => repeat(times, || scroll(&arg("direction"))),
        "open_settings" => crate::panel::open(false).map(|()| "Opened my settings.".into()),
        "pair_phone" => crate::panel::open(true).map(|()| "The QR code is on the PC's screen, to be scanned with the Power app.".into()),
        "appearance" => crate::widget::adjust(&arg("change")).map(|()| "Changed.".into()),
        "type_text" => {
            let text = arg("text");
            if screen::terminal_in_front()
                && !confirm(&if lang::indonesian() {
                    format!("Yang terbuka di depan adalah terminal. Boleh saya ketik {text} di sana?")
                } else {
                    format!("A terminal is in front. Should I type {text} into it?")
                })
            {
                Err(refused())
            } else {
                screen::type_text(&text).map(|()| "Typed.".into())
            }
        }
        "press_key" if arg("key") == "close_tab" && !may_close_tab(confirm) => Err(refused()),
        // Elsewhere the address would be typed into whatever is open there, such as a terminal.
        "press_key" if arg("key") == "address_bar" && !browser_in_front() => Err(lang::pick(
            "the window in front is not a browser. Open the address with the open tool instead",
            "jendela di depan bukan browser. Buka alamatnya dengan alat open saja",
        )
        .into()),
        "press_key" => {
            let key = arg("key");
            // Enter in Claude's window or a terminal workspace runs what is there, too.
            let runs = matches!(key.as_str(), "enter" | "paste") && (screen::terminal_in_front() || screen::agent_in_front());
            if runs
                && !confirm(&if lang::indonesian() {
                    format!("Itu bisa menjalankan perintah. Boleh saya tekan {key} di sana?")
                } else {
                    format!("That can run commands. Should I press {key} there?")
                })
            {
                Err(refused())
            } else {
                let times = if REPEATABLE.contains(&key.as_str()) { times } else { 1 };
                repeat(times, || screen::press(&key).map(|()| format!("Pressed {key}.")))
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
            let purpose = if purpose.is_empty() {
                lang::pick("something I cannot describe", "sesuatu yang tidak bisa saya jelaskan")
            } else {
                purpose.trim_end_matches(['.', '?'])
            };
            let warning = warning(&command);
            if confirm(&if lang::indonesian() {
                format!("Boleh saya jalankan perintah untuk {}?{warning}", purpose.trim_start_matches("untuk "))
            } else {
                format!("Should I run a command to {}?{warning}", purpose.trim_start_matches("to "))
            }) {
                powershell(&command)
            } else {
                Err(refused())
            }
        }
        _ => Err(format!("unknown tool {name}")),
    };
    result.unwrap_or_else(|e| format!("Failed: {e}"))
}

/// "Browser" is the default one.
fn app_called(name: &str) -> String {
    browser().filter(|_| is_browser(name)).map_or_else(|| name.into(), |(browser, _)| browser)
}

/// Whether an app has a window or a place in Windows' volume mixer, so that a word can only mean that app.
pub fn is_running(name: &str) -> bool {
    is_browser(name) || is_open(name) || device::has_sound(name)
}

fn browser_in_front() -> bool {
    let file = |path: &str| path.rsplit('\\').next().unwrap_or_default().to_lowercase();
    let front = file(&screen::front().1);
    ["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe"].contains(&front.as_str())
        || !front.is_empty() && browser().is_some_and(|(_, program)| file(&program) == front)
}

/// Windows may open a page behind the window in use; what is looked at and typed next would then go wrong.
/// False when it stays behind, as it does while the owner is busy in another window.
pub fn show_browser() -> bool {
    let Some((name, _)) = browser().filter(|_| !browser_in_front()) else { return true };
    screen::switch_to(&name).map_err(|why| log!("  (the browser stays behind: {why})")).is_ok()
}

/// Close every tab but the one in front, known by the window's title. A tab with the same title stays, too: better
/// one left open than the wrong one closed.
fn close_others(title: impl Fn() -> String, mut press: impl FnMut(&str) -> Result<(), String>) -> Result<usize, String> {
    let keep = title();
    for closed in 0..50 {
        if title() == keep {
            press("next_tab")?;
            if title() == keep {
                return Ok(closed);
            }
        }
        press("close_tab")?;
    }
    Err("there are still tabs open".into())
}

/// Close the tabs at these places ("2", "1,3", "last"; "list" closes none), then show the one that was in front
/// again. Says what is open afterwards, so that nobody has to look at the screen to know.
fn close_numbered(
    which: &str,
    tabs: impl Fn() -> Vec<(String, bool)>,
    select: impl Fn(usize) -> bool,
    mut close: impl FnMut() -> Result<(), String>,
) -> Result<String, String> {
    let open = tabs();
    if open.is_empty() {
        return Err(lang::pick("I see no tabs in the front window, sir", "Saya tidak melihat tab di jendela depan, Tuan").into());
    }
    let mut places = Vec::new();
    for word in which.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && *w != "list") {
        let number = if word == "last" { Some(open.len()) } else { word.parse().ok() };
        let Some(number) = number.filter(|n| (1..=open.len()).contains(n)) else {
            return Err(match lang::indonesian() {
                true => format!("Tab yang terbuka hanya {}, Tuan", open.len()),
                false => format!("There are only {} tabs open, sir", open.len()),
            });
        };
        places.push(number - 1);
    }
    places.sort_unstable();
    places.dedup();
    // The last tab takes the window with it, and a half-heard request has asked for that once.
    if !places.is_empty() && places.len() == open.len() {
        return Err(lang::pick(
            "that would close every tab and the window with them, sir. Say close the browser if you mean it",
            "itu akan menutup semua tab beserta jendelanya, Tuan. Bilang tutup browser kalau memang itu maksudnya",
        )
        .into());
    }
    // From the right, so that the places still to be closed do not move.
    for &place in places.iter().rev() {
        if !select(place) {
            return Err("that tab could not be brought to the front".into());
        }
        close()?;
    }
    if let Some(front) = open.iter().position(|t| t.1).filter(|p| !places.is_empty() && !places.contains(p)) {
        select(front - places.iter().filter(|p| **p < front).count());
    }
    let left =
        tabs().iter().enumerate().map(|(i, t)| format!("{}. {}{}", i + 1, t.0, if t.1 { " (in front)" } else { "" })).collect::<Vec<_>>();
    Ok(format!("Closed {} tabs. Open now: {}", places.len(), left.join("; ")))
}

/// A tab of a terminal, or of a place where an agent works, is only closed after a yes.
fn may_close_tab(confirm: &mut dyn FnMut(&str) -> bool) -> bool {
    !(screen::terminal_in_front() || screen::agent_in_front())
        || confirm(lang::pick(
            "That can stop what is running there. Should I close the tab?",
            "Itu bisa menghentikan yang sedang berjalan di sana. Boleh saya tutup tabnya?",
        ))
}

/// What can be answered exactly without the model.
pub fn answer(request: &str) -> Option<String> {
    let clock = match answers::clock_wanted(request) {
        Some(answers::Clock::Time(None)) => Some(reminders::time()),
        Some(answers::Clock::Time(Some(city))) => Some(web::time_in(&city).unwrap_or_else(|why| why)),
        Some(answers::Clock::Date) => Some(reminders::date()),
        Some(answers::Clock::Day(days)) => Some(reminders::date_in(days)),
        None => None,
    };
    clock
        .or_else(|| reminders::until(request))
        .or_else(|| answers::sum(request))
        .or_else(|| answers::convert(request))
        .or_else(|| device::asked(request))
        .or_else(|| chance::asked(request))
        .or_else(|| web::news_wanted(request).then(|| web::news().unwrap_or_else(|why| why)))
}

/// Whether the weather can be told without asking for a city.
pub fn knows_home() -> bool {
    web::home().is_some()
}

pub fn weather_today() -> Result<String, String> {
    web::weather("", "")
}

pub fn is_open(name: &str) -> bool {
    screen::is_open(name)
}

/// Whether `name` is certainly an installed app, so that it can be opened without asking the model.
pub fn is_app(name: &str) -> bool {
    apps::find(name).is_some_and(|(_, sure)| sure)
}

/// Asked when a new colour was wanted but not understood.
pub fn which_colour() -> &'static str {
    lang::pick(
        "Which colour, sir? Gold, blue, red, green, purple or white.",
        "Warna apa, Tuan? Pilihannya emas, biru, merah, hijau, ungu, atau putih.",
    )
}

pub fn refused() -> String {
    lang::pick("Very well, sir, I left it alone.", "Baik, Tuan, tidak jadi.").into()
}

pub fn is_yes(answer: &str) -> bool {
    // Chinese punctuation separates, the rest is dropped: "yes," is "yes" and "好的，Power" is two words.
    let words: String = answer
        .to_lowercase()
        .chars()
        .filter_map(|c| if c.is_alphabetic() || c == ' ' { Some(c) } else { (!c.is_ascii()).then_some(' ') })
        .collect();
    // Whisper writes "Peter" after a yes as "bitte" or "bitter"; "yep, yep, yep" is one yes.
    // "Iya, Power" said quickly comes out as "IAPower".
    let words = words.split_whitespace().map(|w| w.trim_end_matches("power"));
    let mut words: Vec<&str> = words.filter(|w| !matches!(*w, "" | "peter" | "bitte" | "bitter" | "please")).collect();
    words.dedup();
    matches!(
        words.join(" ").as_str(),
        "是" | "是的"
            | "好"
            | "好的"
            | "可以"
            | "确认"
            | "对"
            | "yes"
            | "yes do it"
            | "yeah"
            | "yep"
            | "yeps"
            | "ya"
            | "iya"
            | "ia"
            | "ya tuan"
            | "ya boleh"
            | "iya boleh"
            | "boleh"
            | "ya silakan"
            | "silakan"
            | "ya lakukan"
            | "ya jalankan"
    )
}

fn media(action: &str) -> Result<String, String> {
    let (key, times) = match action {
        // A small model says "pause", whatever the list.
        "play_pause" | "pause" | "play" => (VK_MEDIA_PLAY_PAUSE, 1),
        "next" => (VK_MEDIA_NEXT_TRACK, 1),
        "previous" => (VK_MEDIA_PREV_TRACK, 1),
        // Each press is 2 %: five of them is an audible step.
        "volume_up" => (VK_VOLUME_UP, 5),
        "volume_down" => (VK_VOLUME_DOWN, 5),
        // Not the mute key: that turns it around, so "unmute" silenced a PC that could be heard.
        "mute" | "unmute" => return device::set_mute(action == "mute"),
        _ => return Err(format!("unknown media action {action}")),
    };
    for _ in 0..times {
        unsafe {
            keybd_event(key as u8, 0, 0, 0);
            keybd_event(key as u8, 0, KEYEVENTF_KEYUP, 0);
        }
    }
    screen::ours();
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
    screen::hands_off()?;
    unsafe {
        keybd_event(key as u8, 0, KEYEVENTF_EXTENDEDKEY, 0);
        keybd_event(key as u8, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
    }
    screen::ours();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_action_is_repeated_ten_times_at_most() {
        for (asked, done) in [(0, 1), (1, 1), (3, 3), (500, 10)] {
            let mut count = 0;
            let mut act = || {
                count += 1;
                Ok(String::new())
            };
            // Without the pauses this would only count.
            repeat(asked, &mut act).unwrap();
            assert_eq!(count, done);
        }
    }

    #[test]
    fn tabs_are_closed_by_their_places() {
        let browser = std::cell::RefCell::new((vec!["a", "b", "c", "d"], 1usize));
        let run = |which: &str| {
            close_numbered(
                which,
                || {
                    let b = browser.borrow();
                    b.0.iter().enumerate().map(|(i, t)| (t.to_string(), i == b.1)).collect()
                },
                |place| {
                    browser.borrow_mut().1 = place;
                    true
                },
                || {
                    let (tabs, at) = &mut *browser.borrow_mut();
                    tabs.remove(*at);
                    *at = (*at).min(tabs.len().saturating_sub(1));
                    Ok(())
                },
            )
        };
        assert_eq!(run("1, 3").unwrap(), "Closed 2 tabs. Open now: 1. b (in front); 2. d");
        assert!(run("5").is_err() && run("0").is_err() && run("1,2").is_err(), "the whole window is not closed");
        assert_eq!(run("last").unwrap(), "Closed 1 tabs. Open now: 1. b (in front)");
        assert_eq!(run("list").unwrap(), "Closed 0 tabs. Open now: 1. b (in front)");
    }

    #[test]
    fn every_tab_but_the_one_in_front_is_closed() {
        for (tabs, front, left) in [(vec!["a", "b", "c", "d"], 1, 1), (vec!["a", "b", "c"], 2, 1), (vec!["a"], 0, 1)] {
            let browser = std::cell::RefCell::new((tabs.clone(), front));
            let closed = close_others(
                || {
                    let b = browser.borrow();
                    b.0[b.1].to_string()
                },
                |key| {
                    let (tabs, at) = &mut *browser.borrow_mut();
                    if key == "close_tab" {
                        tabs.remove(*at);
                        *at = (*at).min(tabs.len() - 1);
                    } else {
                        *at = (*at + 1) % tabs.len();
                    }
                    Ok(())
                },
            );
            assert_eq!(closed, Ok(tabs.len() - left));
            assert_eq!(browser.into_inner().0, [tabs[front]]);
        }
    }

    #[test]
    fn only_a_clear_yes_counts() {
        assert!(is_yes("Yes."));
        assert!(is_yes("Ya.") && is_yes("Iya, boleh.") && !is_yes("Ya jangan"));
        assert!(is_yes("yes, do it"));
        assert!(is_yes("IAPower.") && is_yes("Ya, Power.") && !is_yes("Tidak Power.") && !is_yes("Power."));
        assert!(is_yes("好的。") && is_yes("是的，Power") && !is_yes("不是") && !is_yes("不好"));
        assert!(is_yes("Yes please, Power."));
        assert!(is_yes("Yes, bitter.") && is_yes("Yep, yep, yep.") && is_yes("Yeps.") && !is_yes("Bitte.") && !is_yes("Okay."));
        for no in ["no", "yes no", "I said yesterday", "do not", ""] {
            assert!(!is_yes(no), "{no}");
        }
    }
}
