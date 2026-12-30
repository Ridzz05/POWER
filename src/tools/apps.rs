//! Which installed app, or shortcut on the desktop, the owner means.

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
};

#[cfg(windows)]
use windows::{
    core::{Result, GUID},
    Win32::{
        System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_MULTITHREADED},
        UI::Shell::{
            BHID_EnumItems, FOLDERID_AppsFolder, FOLDERID_Desktop, IEnumShellItems, IShellItem, SHGetKnownFolderItem, KF_FLAG_DEFAULT,
            SIGDN, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
        },
    },
};

use crate::{log, text};

/// An app by the name Windows shows, and what opens it.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub name: String,
    pub file: String,
}

#[cfg(windows)]
fn items(folder: &GUID, path: SIGDN) -> Result<Vec<App>> {
    let text = |item: &IShellItem, form| unsafe {
        let text = item.GetDisplayName(form)?;
        let copy = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0 as *const _));
        Ok::<_, windows::core::Error>(copy)
    };
    let mut all = Vec::new();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let folder: IShellItem = SHGetKnownFolderItem(folder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut next = [None];
            items.Next(&mut next, None)?;
            let [Some(item)] = next else { return Ok(all) };
            if let (Ok(name), Ok(file)) = (text(&item, SIGDN_NORMALDISPLAY), text(&item, path)) {
                all.push(App { name, file });
            }
        }
    }
}

#[cfg(windows)]
/// Everything in the Start menu, Store apps included, and the shortcuts on the desktop, wherever OneDrive keeps it.
fn installed() -> Vec<App> {
    let read = |folder, path| {
        items(folder, path).unwrap_or_else(|e| {
            log!("  (apps: {e})");
            Vec::new()
        })
    };
    let start = read(&FOLDERID_AppsFolder, SIGDN_PARENTRELATIVEPARSING);
    let start = start.into_iter().map(|app| App { file: format!(r"shell:AppsFolder\{}", app.file), ..app });
    let desktop = read(&FOLDERID_Desktop, SIGDN_DESKTOPABSOLUTEPARSING);
    let shortcut = |app: &App| [".lnk", ".url"].iter().any(|end| app.file.to_lowercase().ends_with(end));
    start.chain(desktop.into_iter().filter(shortcut)).collect()
}

/// The words that tell apps apart: "Microsoft Word" is "Word", "aplikasi Docker Desktop" is "Docker".
fn words(name: &str) -> Vec<String> {
    let name = name.to_lowercase().replace(['\'', '\u{2019}'], "").replace("vs code", "visual studio code");
    let all: Vec<String> = text::words(&name).into_iter().map(Into::into).collect();
    let common = ["microsoft", "aplikasi", "app", "application", "game", "desktop", "the", "a", "my", "saya", "di"];
    let telling: Vec<String> = all.iter().filter(|w| !common.contains(&w.as_str())).cloned().collect();
    if telling.is_empty() {
        all
    } else {
        telling
    }
}

/// What comes along with an app and is only meant when it is named in full.
fn is_extra(name: &str) -> bool {
    let extras = [
        "uninstall", "uninstaller", "hapus", "help", "manual", "manuals", "documentation", "docs", "faq", "faqs", "website", "release",
        "readme", "preferences", "reset", "updater", "reporter", "tutorial", "troubleshooter", "support", "config", "samples",
    ];
    words(name).iter().any(|w| extras.contains(&w.as_str()))
}

/// How alike two names are, 0 to 1, by the letters to change (Levenshtein).
fn alike(a: &str, b: &str) -> f32 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let change = corner + (x != y) as usize;
            corner = row[j + 1];
            row[j + 1] = change.min(corner + 1).min(row[j] + 1);
        }
    }
    1.0 - row[b.len()] as f32 / a.len().max(b.len()).max(1) as f32
}

/// How well `name` fits what was said: 0 is the very name, up to 3 the same words or their beginning, then ever less alike.
pub fn rank(said: &str, name: &str) -> Option<usize> {
    let (wanted, words) = (words(said), words(name));
    let (whole, joined) = (wanted.concat(), words.concat());
    if whole.is_empty() {
        None
    } else if name.eq_ignore_ascii_case(said.trim()) {
        Some(0)
    } else if joined == whole {
        Some(1)
    } else if whole.len() < 3 {
        None
    } else if joined.starts_with(&whole) {
        Some(2)
    } else if wanted.iter().all(|w| words.iter().any(|n| n.starts_with(w.as_str()))) {
        Some(3)
    } else {
        let alike = alike(&whole, &joined);
        (alike >= 0.65).then_some(1000 - (alike * 900.0) as usize)
    }
}

/// The app meant by `said`, and whether that is certain: a name that only sounds alike is worth a question.
fn pick(said: &str, apps: Vec<App>) -> Option<(App, bool)> {
    // "Buka Power" is not PowerPoint.
    if words(said).concat() == "power" {
        return None;
    }
    let rank = |app: &App| rank(said, &app.name).filter(|rank| *rank == 0 || !is_extra(&app.name));
    let best = apps.into_iter().filter_map(|app| Some((rank(&app)?, app.name.len(), app))).min_by_key(|(rank, length, _)| (*rank, *length));
    // Up to 235: at most one letter in seven differs, as in "ibis paint x".
    best.map(|(rank, _, app)| (app, rank <= 235))
}

/// The list as it was last read. Reading it takes from a third of a second to a whole one.
static KNOWN: Mutex<Vec<App>> = Mutex::new(Vec::new());

/// To open it: the list is read again for what is not certainly on it.
pub fn find(said: &str) -> Option<(App, bool)> {
    let known = KNOWN.lock().unwrap().clone();
    if let Some(found) = pick(said, known).filter(|(_, sure)| *sure) {
        return Some(found);
    }
    let all = installed();
    KNOWN.lock().unwrap().clone_from(&all);
    pick(said, all)
}

/// Whether it is certainly installed, at once: "buka pintu garasi" must not wait for the list. What was installed a moment
/// ago is known the next time, and `find` sees it already.
pub fn is_known(said: &str) -> bool {
    let known = KNOWN.lock().unwrap().clone();
    if known.is_empty() {
        return find(said).is_some_and(|(_, sure)| sure);
    }
    let sure = pick(said, known).is_some_and(|(_, sure)| sure);
    if !sure {
        read_again();
    }
    sure
}

/// In the background, once at a time.
pub fn read_again() {
    static READING: AtomicBool = AtomicBool::new(false);
    if !READING.swap(true, Ordering::Relaxed) {
        thread::spawn(|| {
            let all = installed();
            *KNOWN.lock().unwrap() = all;
            READING.store(false, Ordering::Relaxed);
        });
    }
}

#[cfg(not(windows))]
fn installed() -> Vec<App> {
    Vec::new() // not listed on this system yet
}

#[cfg(windows)]
#[cfg(test)]
mod tests {
    use windows::{core::HSTRING, Win32::UI::Shell::SHCreateItemFromParsingName};

    use super::*;

    #[test]
    fn apps_are_found_by_the_names_people_use() {
        let names = [
            "Word", "WordPad", "Excel", "ibisPaint", "Paint", "Camera", "Office Language Preferences", "Visual Studio",
            "Visual Studio Code", "Visual Studio Installer", "Docker Desktop", "Assassin's Creed Shadows", "Forza Horizon 6",
            "Uninstall Zoom Workplace", "Zoom Workplace", "Steam", "Steam Support Center", "EA", "EA app Updater", "PowerPoint",
            "WhatsApp", "Football Life 2026",
        ];
        let find = |said: &str| {
            let apps = names.iter().map(|n| App { name: n.to_string(), file: n.to_string() }).collect();
            pick(said, apps).map(|(app, sure)| (app.name, sure))
        };
        for (said, name) in [
            ("Microsoft Word", "Word"),
            ("word", "Word"),
            ("a word", "Word"),
            ("ibis Paint", "ibisPaint"),
            ("ibis-paint-x", "ibisPaint"),
            ("vs code", "Visual Studio Code"),
            ("docker", "Docker Desktop"),
            ("Assassins Creed", "Assassin's Creed Shadows"),
            ("forza", "Forza Horizon 6"),
            ("zoom", "Zoom Workplace"),
            ("aplikasi Steam", "Steam"),
            ("ea", "EA"),
            ("Uninstall Zoom Workplace", "Uninstall Zoom Workplace"),
            ("whats app", "WhatsApp"),
            ("Football Life", "Football Life 2026"),
        ] {
            assert_eq!(find(said), Some((name.into(), true)), "{said}");
        }
        // Misheard: found, but asked about first.
        for (said, name) in [("ibis pen", "ibisPaint"), ("kamera", "Camera")] {
            assert_eq!(find(said), Some((name.into(), false)), "{said}");
        }
        for none in ["office", "Photoshop", "logoff", "Power", "", "?"] {
            assert_eq!(find(none), None, "{none}");
        }
    }

    /// `cargo test every_app -- --nocapture` lists them.
    #[test]
    fn every_app_and_desktop_shortcut_can_be_opened_by_its_name() {
        let all = installed();
        for app in &all {
            let item = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(&app.file), None) };
            assert!(item.is_ok(), "Windows does not know {app:?}");
        }
        for app in all.iter().filter(|app| !app.file.starts_with("shell:")) {
            println!("desktop: {}", app.name);
            let (found, sure) = pick(&app.name, all.clone()).expect(&app.name);
            assert!(sure && found.name.eq_ignore_ascii_case(&app.name), "{app:?} became {found:?}");
        }
        println!("{} in all", all.len());
    }

    #[test]
    fn windows_tells_what_is_installed() {
        let (app, sure) = find("File Explorer").expect("every Windows has it");
        assert!(sure && app.file.starts_with(r"shell:AppsFolder\"), "{app:?}");
        assert!(is_known("File Explorer") && !is_known("pintu garasi"));
    }
}
