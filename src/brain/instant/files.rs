//! Folders, files and drives.

use serde_json::json;

use super::{after, has, windows::names_app, Command};

/// The kind comes first, and "file foto" may narrow it; "foto" alone may be one on the web.
const KINDS: [&str; 16] = [
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "word", "excel", "powerpoint", "foto", "gambar", "photo", "picture", "image",
    "video",
];

pub fn is_folder(word: &str) -> bool {
    matches!(word, "folder" | "folders" | "foldernya" | "direktori" | "directory")
}

/// "Buka folder skripsi di drive D", "open my downloads folder", "buka drive C", "buka PDF skripsi bab 2": where to look
/// and for what.
pub fn wanted(text: &str) -> Option<Command> {
    let verbs = ["buka ", "bukain ", "open ", "tampilkan ", "tunjukkan ", "show me ", "show ", "masuk ke ", "go to "];
    let mut words: Vec<&str> = after(text, &verbs)?.split_whitespace().collect();
    words.drain(..words.iter().take_while(|w| matches!(**w, "the" | "my")).count());
    let kind = take_kind(&mut words)?;
    let drive = take_drive(&mut words, kind.is_empty())?;
    // "Folder ini", "folder yang di layar": to be looked at, and that is the model's.
    if has(&words, &["ini", "itu", "tadi", "layar", "this", "that", "screen", "baru", "new"]) {
        return None;
    }
    words.retain(|w| !is_folder(w) && !matches!(*w, "yang" | "bernama" | "namanya" | "named" | "called" | "the" | "dalam" | "inside"));
    // Which app to open it with, or which is the newest, is for the model.
    if !kind.is_empty() && has(&words, &["dengan", "pakai", "with", "using", "terbaru", "terakhir", "latest", "last", "manager"]) {
        return None;
    }
    let text = words.join(" ");
    let (name, inside) = name_and_place(&text);
    if kind.is_empty() {
        return (!name.is_empty() || !drive.is_empty()).then(|| ("open_folder", json!({"name": name, "inside": inside, "drive": drive})));
    }
    // "skripsi.pdf", "skripsi titik pdf": the ending says more than "file".
    let name = name.replace(" titik ", ".").replace(" dot ", ".");
    let is_ending =
        |e: &str| (2..=5).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric()) && !e.chars().all(|c| c.is_ascii_digit());
    let (name, kind) = name.rsplit_once('.').filter(|(_, e)| is_ending(e)).unwrap_or((&name, kind));
    let app =
        matches!(inside, "word" | "microsoft word" | "excel" | "powerpoint" | "notepad" | "chrome" | "browser" | "vs code" | "whatsapp");
    (!name.is_empty() && !app).then(|| ("open_file", json!({"name": name, "inside": inside, "drive": drive, "kind": kind})))
}

/// The kind of file, taken off the front; "" for a folder. None for an installed app, which goes before a file of that name.
fn take_kind<'a>(words: &mut Vec<&'a str>) -> Option<&'a str> {
    let kind = match words.first() {
        Some(&("file" | "filenya" | "berkas" | "dokumen" | "document")) => "file",
        Some(&first) if KINDS[..7].contains(&first) => first,
        _ => return Some(""),
    };
    if names_app(&words.join(" ")) {
        return None;
    }
    words.remove(0);
    let narrower = words.first().copied().filter(|w| kind == "file" && KINDS.contains(w));
    if narrower.is_some() {
        words.remove(0);
    }
    Some(narrower.unwrap_or(kind))
}

/// The letter of the drive, taken out with the words around it; "" when none is named. None when nothing here is a place.
fn take_drive(words: &mut Vec<&str>, folder: bool) -> Option<String> {
    let is_place = |w: &str| matches!(w, "di" | "in" | "on" | "dari" | "from" | "ke");
    let is_letter = |w: &str| w.len() == 1 && w.chars().all(|c| c.is_ascii_lowercase());
    // As the letters are heard: "drive D", "drive de", "di D".
    if let Some(mut at) = words.iter().position(|w| matches!(*w, "drive" | "disk" | "disc" | "partisi" | "hardisk" | "harddisk")) {
        let drive = match words.get(at + 1)?.trim_end_matches(':') {
            "ce" | "si" | "see" | "sea" => "c",
            "de" | "di" | "dee" | "the" => "d",
            one if is_letter(one) => one,
            _ => return None,
        };
        words.drain(at..at + 2);
        while at > 0 && (is_place(words[at - 1]) || matches!(words[at - 1], "local" | "lokal" | "the")) {
            at -= 1;
            words.remove(at);
        }
        return Some(drive.into());
    }
    if folder && !words.iter().any(|w| is_folder(w)) {
        return None;
    }
    if let [.., place, letter] = words[..] {
        let letter = letter.trim_end_matches(':');
        if is_place(place) && is_letter(letter) {
            words.truncate(words.len() - 2);
            return Some(letter.into());
        }
    }
    Some(String::new())
}

/// "Laporan di folder kerja": the name, and where it is said to be, unless that is only this PC.
fn name_and_place(text: &str) -> (&str, &str) {
    let text = text.trim();
    let places = [" di ", " in ", " dari ", " from "].iter().filter_map(|place| Some((text.rfind(place)?, place.len())));
    let (name, inside) = places.max().map_or((text, ""), |(at, long)| (&text[..at], text[at + long..].trim()));
    let here = [
        "laptop", "laptop saya", "komputer", "komputer saya", "pc", "pc saya", "explorer", "file explorer", "my computer", "my pc",
        "my laptop",
    ];
    let name = name.trim_start_matches("my ").trim_end_matches(" saya").trim();
    (if matches!(name, "saya" | "my" | "di" | "in") { "" } else { name }, if here.contains(&inside) { "" } else { inside })
}

#[cfg(test)]
mod tests {
    use super::{super::parse, *};

    #[test]
    fn folders_and_files_are_opened() {
        for (said, name, inside, drive) in [
            ("Buka folder project dude", "project dude", "", ""),
            ("Tolong bukakan saya folder Skripsi Bab 2 di drive D dong", "skripsi bab 2", "", "d"),
            ("buka folder music di D", "music", "", "d"),
            ("Buka drive D:", "", "", "d"),
            ("buka local disk C", "", "", "c"),
            ("Buka folder src di folder project dude", "src", "project dude", ""),
            ("buka folder laporan di dalam folder kerja di drive de", "laporan", "kerja", "d"),
            ("buka folder download saya di laptop", "download", "", ""),
            ("Open my projects folder", "projects", "", ""),
            ("Open the src folder in project dude", "src", "project dude", ""),
            ("buka folder yang bernama tugas akhir", "tugas akhir", "", ""),
        ] {
            assert_eq!(parse(said), Some(("open_folder", json!({"name": name, "inside": inside, "drive": drive}))), "{said}");
        }
        for (said, name, inside, drive, kind) in [
            ("Buka file skripsi bab 2", "skripsi bab 2", "", "", "file"),
            ("Tolong bukakan saya PDF skripsi bab 2 dong", "skripsi bab 2", "", "", "pdf"),
            ("Buka file Laporan.xlsx di drive D", "laporan", "", "d", "xlsx"),
            ("buka file skripsi titik pdf", "skripsi", "", "", "pdf"),
            ("Buka dokumen CV saya", "cv", "", "", "file"),
            ("buka file foto wisuda di folder keluarga", "wisuda", "keluarga", "", "foto"),
            ("Open the file budget 2026 in my documents", "budget 2026", "my documents", "", "file"),
            ("buka file bab 1.2", "bab 1.2", "", "", "file"),
        ] {
            let args = json!({"name": name, "inside": inside, "drive": drive, "kind": kind});
            assert_eq!(parse(said), Some(("open_file", args)), "{said}");
        }
        for said in [
            "Buka file ini",
            "buka file",
            "buka file saya",
            "buka foto kucing",
            "buka file skripsi dengan Word",
            "buka file skripsi di Word",
            "Buka PDF terbaru",
            "buka video kucing lucu",
            "buka file skripsi di google drive",
            "buka file skripsi dan kirim ke dosen",
        ] {
            assert!(parse(said).is_none(), "{said}");
        }
        for said in [
            "Buka folder ini",
            "buatkan folder baru di D",
            "Buka folder skripsi dan hapus isinya",
            "Buka folder yang di layar",
            "buka folder",
        ] {
            assert!(parse(said).is_none(), "{said}");
        }
    }
}
