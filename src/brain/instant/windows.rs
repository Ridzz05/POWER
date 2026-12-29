//! Apps and their windows.

use serde_json::json;

use super::{after, files::is_folder, has, Command};
use crate::tools;

/// "Buka Word", "open Steam": an app that is certainly installed, or the browser. The model at times makes a website or
/// another app of it.
pub fn app(text: &str) -> Option<Command> {
    let closed = after(text, &["tutup ", "close ", "exit ", "quit ", "keluar dari "]);
    if closed.is_some_and(tools::is_browser) {
        return Some(("close_app", json!({"app": "browser"})));
    }
    if let Some(app) = closed.filter(|app| tools::is_open(app) || tools::is_app(app)) {
        return Some(("close_app", json!({"app": app})));
    }
    let shown = ["pindah ke ", "beralih ke ", "kembali ke ", "tampilkan ", "switch to ", "go back to ", "go to ", "show me ", "show "];
    if let Some(app) = after(text, &shown) {
        let app = app.trim_start_matches("jendela ").trim_start_matches("aplikasi ").trim_end_matches(" window");
        if tools::is_open(app) || tools::is_browser(app) {
            return Some(("switch_to", json!({"app": app})));
        }
    }
    let name = after(text, &["buka ", "open ", "launch "])?;
    // "Buka folder" or "buka file", with no name, is not an app that happens to start with that word.
    let folder = name.split(' ').any(is_folder)
        || ["file", "berkas", "dokumen", "document", "pdf"].contains(&name.split(' ').next()?)
            && !name.starts_with("file explorer")
            && !names_app(name);
    (tools::is_browser(name) || !folder && name.split(' ').count() <= 5 && tools::is_app(name)).then(|| ("open", json!({"target": name})))
}

/// "PDF Reader", "Document Scanner": more than the kind of a file, and installed.
pub fn names_app(name: &str) -> bool {
    name.split(' ').filter(|w| !matches!(*w, "saya" | "my" | "the")).count() > 1 && tools::is_app(name)
}

/// "Tutup semua aplikasi kecuali Chrome dan Word", "close everything except Spotify": what stays open, "" for the window in
/// front. `original` still has the commas between the names.
pub fn all_but(text: &str, original: &str) -> Option<Command> {
    let sep = [" kecuali ", " selain ", " except for ", " except ", " but "].into_iter().find(|sep| text.contains(sep))?;
    let (order, _) = text.split_once(sep)?;
    let what = after(order, &["tutup ", "close ", "quit "])?;
    let words: Vec<&str> = what.split_whitespace().collect();
    let all = ["semua", "semuanya", "all", "everything"];
    let about = [
        "aplikasi", "aplikasinya", "program", "programnya", "jendela", "jendelanya", "app", "apps", "programs", "windows", "the", "my",
        "open", "yang", "terbuka", "saya",
    ];
    if !has(&words, &all) || !words.iter().all(|w| all.contains(w) || about.contains(w)) {
        return None;
    }
    let lower = original.to_lowercase();
    let names = lower.split_once(sep)?.1.replace(" dan ", ",").replace(" and ", ",").replace(" & ", ",");
    let mut keep = Vec::new();
    for name in names.split(',') {
        let idle =
            ["the", "my", "aplikasi", "jendela", "dan", "and", "dong", "ya", "power", "peter", "please", "tuan", "saja", "aja", "app"];
        let words: Vec<&str> = name.split_whitespace().filter(|w| !idle.contains(w)).collect();
        match words.join(" ").as_str() {
            "" => {}
            "ini" | "yang ini" | "this" | "this one" | "this window" => keep.push(String::new()),
            // Tabs are the browser's own, and "yang di layar" is for the model to find.
            name if words.iter().any(|w| matches!(*w, "tab" | "tabs" | "yang" | "itu" | "that")) || name.is_empty() => return None,
            name => keep.push(name.into()),
        }
    }
    (!keep.is_empty()).then(|| ("close_all_but", json!({"keep": keep})))
}

/// "The second monitor", "layar sebelah": which one.
fn monitor_named(place: &str) -> Option<&'static str> {
    let screen = ["monitor", "layar", "screen", "display"];
    let (screens, which): (Vec<&str>, Vec<&str>) =
        place.split_whitespace().filter(|word| !["the", "my"].contains(word)).partition(|word| screen.contains(word));
    match (screens.len(), which.as_slice()) {
        (1, ["1" | "satu" | "pertama" | "utama" | "one" | "first" | "main" | "primary"]) => Some("first_monitor"),
        (1, ["2" | "dua" | "kedua" | "two" | "second"]) => Some("second_monitor"),
        (1, ["lain" | "sebelah" | "satunya" | "berikutnya" | "other" | "next"]) => Some("other_monitor"),
        _ => None,
    }
}

/// The window of an app that is open, or the one in front.
pub fn arrange(text: &str) -> Option<Command> {
    let (how, app) = window_named(text).filter(|(_, app)| app.is_empty() || tools::is_open(app) || tools::is_browser(app))?;
    Some(("arrange", json!({"how": how, "app": app})))
}

/// "Minimize Spotify", "geser Chrome ke kiri", "move it to the other monitor": what to do with the window of which app, ""
/// for the one in front.
fn window_named(text: &str) -> Option<(&'static str, &str)> {
    let whole = [
        ("minimize", &["minimize ", "minimise ", "minimalkan ", "kecilkan jendela "][..]),
        ("maximize", &["maximize ", "maximise ", "maksimalkan ", "besarkan jendela "]),
    ];
    let found = whole.iter().find_map(|(how, verbs)| Some((*how, after(text, verbs)?)));
    let sides = [
        ("left", [" ke kiri", " di kiri", " to the left", " on the left", " left"]),
        ("right", [" ke kanan", " di kanan", " to the right", " on the right", " right"]),
    ];
    let (how, name) = found.or_else(|| {
        let moved = after(text, &["geser ", "pindahkan ", "taruh ", "snap ", "put ", "move "])?;
        let monitor = [" ke ", " di ", " to ", " on "].iter().find_map(|to| {
            let (name, place) = moved.rsplit_once(to)?;
            Some((monitor_named(place)?, name))
        });
        monitor.or_else(|| sides.iter().find_map(|(how, ends)| Some((*how, ends.iter().find_map(|end| moved.strip_suffix(end))?))))
    })?;
    let name = ["the ", "jendela ", "aplikasi "].iter().fold(name, |name, lead| name.strip_prefix(lead).unwrap_or(name));
    let name = name.strip_suffix(" window").unwrap_or(name);
    if how.ends_with("monitor") && ["jendela", "jendelanya", "ini", "window", "this", "it"].contains(&name) {
        return Some((how, ""));
    }
    (!name.is_empty()).then_some((how, name))
}

#[cfg(test)]
mod tests {
    use super::{super::parse, *};

    #[test]
    fn an_app_is_opened_or_closed() {
        for (said, name, args) in [
            ("tutup setting.", "close_settings", json!({})),
            ("Tutup setting power.", "close_settings", json!({})),
            ("Tutup browser saya, Power.", "close_app", json!({"app": "browser"})),
            ("close my browser", "close_app", json!({"app": "browser"})),
            ("Buka browser saya", "open", json!({"target": "browser saya"})),
            ("Bukakan saya File Explorer", "open", json!({"target": "file explorer"})),
        ] {
            assert_eq!(parse(said).map(|p| p.0), Some(name), "{said}");
            assert!(name == "open" || parse(said).unwrap().1 == args, "{said}");
        }
    }

    #[test]
    fn a_window_is_known_by_its_app() {
        for (said, how, app) in [
            ("minimize spotify", "minimize", "spotify"),
            ("maksimalkan jendela word", "maximize", "word"),
            ("geser chrome ke kiri", "left", "chrome"),
            ("snap the notepad window to the right", "right", "notepad"),
            ("pindahkan chrome ke monitor kedua", "second_monitor", "chrome"),
            ("move the spotify window to the other screen", "other_monitor", "spotify"),
            ("geser jendela ini ke layar sebelah", "other_monitor", ""),
            ("put it on my main monitor", "first_monitor", ""),
            ("move the window to monitor 2", "second_monitor", ""),
        ] {
            assert_eq!(window_named(said), Some((how, app)), "{said}");
        }
        for said in ["geser ke kiri", "geser ke bawah", "buka spotify", "maksimalkan", "pindahkan chrome ke layar"] {
            assert_eq!(window_named(said), None, "{said}");
        }
        assert_eq!(parse("Pindahkan jendela ke monitor kedua."), Some(("arrange", json!({"how": "second_monitor", "app": ""}))));
        // Not a window that is open: the model's.
        assert!(parse("Minimize the noise in this photo").is_none());
    }

    #[test]
    fn everything_but_what_was_named_is_closed() {
        for (said, keep) in [
            ("Tutup semua aplikasi kecuali Chrome.", vec!["chrome"]),
            ("Tolong tutup semua kecuali Chrome, Word, dan Spotify dong", vec!["chrome", "word", "spotify"]),
            ("Close everything except Chrome and Visual Studio Code, please.", vec!["chrome", "visual studio code"]),
            ("Close all apps but the browser", vec!["browser"]),
            ("Tutup semua jendela kecuali yang ini", vec![""]),
        ] {
            assert_eq!(parse(said), Some(("close_all_but", json!({"keep": keep}))), "{said}");
        }
        for said in [
            "Jangan tutup semua aplikasi kecuali Chrome",
            "Tutup semua tab kecuali YouTube",
            "Tutup semua aplikasi kecuali tab YouTube",
            "Tutup semua aplikasi",
            "Hapus semua file kecuali skripsi",
            "Tutup semua file di Word kecuali skripsi",
        ] {
            assert!(parse(said).is_none_or(|p| p.0 != "close_all_but"), "{said}");
        }
    }
}
