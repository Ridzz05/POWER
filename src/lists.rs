//! Lists and notes in the owner's own words, kept in `lists.md` to read and correct: a heading for each list, a line for
//! each thing. All of it is understood by its words, so that a small model cannot change what was dictated.

use std::sync::Mutex;

use crate::{config, lang, tools};

/// What was asked of which list.
#[derive(Debug, PartialEq)]
pub enum Wish {
    Add(String, String),
    Remove(String, String),
    Read(String),
    Clear(String),
    Undo(String),
}

/// `lists.md` as it was before the last change, for as long as Power runs.
static BEFORE: Mutex<Option<String>> = Mutex::new(None);

/// The list of loose notes: "catat ...", "take a note ...".
const NOTES: &str = "catatan";

/// "Daftar belanja", "my shopping list", "catatan saya": the name it is kept under, the same in both languages.
fn list_named(said: &str) -> Option<String> {
    let words: Vec<&str> = said.split_whitespace().filter(|w| !matches!(*w, "my" | "the" | "saya" | "aku" | "ku" | "itu")).collect();
    let name = match words[..] {
        ["catatan" | "catatanku" | "catatannya" | "notes" | "note"] => NOTES.into(),
        ["daftar" | "list", ref rest @ ..] | [ref rest @ .., "list"] if !rest.is_empty() && rest.len() <= 3 => rest.join(" "),
        _ => return None,
    };
    Some(match name.as_str() {
        "shopping" | "grocery" | "groceries" | "belanjaan" | "belanjaku" => "belanja".into(),
        "to-do" | "to do" | "todo" | "tugasku" => "tugas".into(),
        _ => name,
    })
}

pub fn wanted(request: &str) -> Option<Wish> {
    let mut said = request.trim().trim_end_matches(['.', '!', '?', ',']);
    // Only ASCII is folded, so that places in one text are the same places in the other.
    for lead in ["power, ", "power ", "tolong ", "coba ", "please ", "can you ", "could you "] {
        if said.to_ascii_lowercase().starts_with(lead) {
            said = &said[lead.len()..];
        }
    }
    let lower = said.to_ascii_lowercase();
    let after = |leads: &[&str]| leads.iter().find(|lead| lower.starts_with(**lead)).map(|lead| lead.len());
    let split = |from: usize, joins: &[&str]| {
        let at = joins.iter().find_map(|join| Some((from + lower[from..].rfind(join)?, join.len())))?;
        let thing = said[from..at.0].trim();
        let list = list_named(&lower[at.0 + at.1..])?;
        (!thing.is_empty()).then(|| (thing.to_string(), list))
    };
    if let Some(from) = after(&["tambahkan ", "tambah ", "masukkan ", "masukin ", "catat ", "tulis ", "add ", "put "]) {
        if let Some((thing, list)) = split(from, &[" ke dalam ", " ke ", " di ", " to ", " on ", " in "]) {
            return Some(Wish::Add(list, thing));
        }
    }
    if let Some(from) = after(&["hapus ", "hapuskan ", "keluarkan ", "coret ", "remove ", "delete ", "take ", "cross "]) {
        if let Some((thing, list)) = split(from, &[" dari ", " di ", " from ", " off "]) {
            return Some(Wish::Remove(list, thing));
        }
    }
    if let Some(from) = after(&["kosongkan ", "hapus semua isi ", "hapus isi ", "clear ", "empty "]) {
        return list_named(&lower[from..]).map(Wish::Clear);
    }
    if let Some(from) = after(&["kembalikan isi ", "kembalikan ", "restore ", "undo "]) {
        return list_named(&lower[from..]).map(Wish::Undo);
    }
    let reads = [
        "apa isi ", "apa saja isi ", "apa saja di ", "apa yang ada di ", "bacakan isi ", "baca isi ", "bacakan ", "baca ", "read me ",
        "read ", "what is on ", "what's on ", "whats on ", "what is in ", "what's in ", "what are ",
    ];
    if let Some(from) = after(&reads) {
        return list_named(&lower[from..]).map(Wish::Read);
    }
    let from = after(&[
        "catat bahwa ", "catat kalau ", "catat: ", "catat ", "buat catatan ", "take a note that ", "take a note", "make a note that ",
        "make a note ", "note that ",
    ])?;
    // "Catat halo di Notepad" is to be typed there.
    let into_app = [" di ", " ke ", " in "].iter().filter_map(|join| lower[from..].rsplit_once(join)).any(|(_, to)| tools::is_app(to));
    let thing = said[from..].trim_start_matches([':', ',', ' ']);
    (!into_app && thing.split(' ').count() > 1).then(|| Wish::Add(NOTES.into(), thing.into()))
}

/// The lines under a list's heading, and where a new one goes.
fn find(text: &str, list: &str) -> Option<(Vec<String>, usize)> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|l| l.strip_prefix("## ").is_some_and(|name| name.trim().eq_ignore_ascii_case(list)))? + 1;
    let end = lines[start..].iter().position(|l| l.starts_with("## ")).map_or(lines.len(), |n| start + n);
    let things = lines[start..end].iter().filter_map(|l| Some(l.trim().strip_prefix("- ")?.to_string())).collect();
    Some((things, start))
}

/// What is on a list, for the briefing; nothing when there is no such list.
pub fn things(list: &str) -> Vec<String> {
    let text = std::fs::read_to_string(config::root().join("lists.md")).unwrap_or_default();
    find(&text, list).map(|f| f.0).unwrap_or_default()
}

/// The file with this list holding exactly `things`; other lists stay as they are.
fn with(text: &str, list: &str, things: &[String]) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let new = things.iter().map(|thing| format!("- {thing}"));
    match find(text, list) {
        Some((_, start)) => {
            let end = lines[start..].iter().position(|l| l.starts_with("## ")).map_or(lines.len(), |n| start + n);
            let last = end == lines.len();
            lines.splice(start..end, new.chain((!last).then(String::new)));
        }
        None => {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push(format!("## {list}"));
            lines.extend(new);
        }
    }
    lines.join("\n") + "\n"
}

fn title(list: &str) -> String {
    match list {
        NOTES => lang::pick("your notes", "catatan Tuan").into(),
        "belanja" => lang::pick("the shopping list", "daftar belanja").into(),
        "tugas" => lang::pick("the to-do list", "daftar tugas").into(),
        other if lang::indonesian() => format!("daftar {other}"),
        other => format!("the {other} list"),
    }
}

/// Carry it out on the text of `lists.md`: the new text, when it changes, and what to say.
fn change(text: &str, wish: &Wish) -> Result<(Option<String>, String), String> {
    let (Wish::Add(list, _) | Wish::Remove(list, _) | Wish::Read(list) | Wish::Clear(list) | Wish::Undo(list)) = wish;
    let (mut things, name) = (find(text, list).map(|f| f.0).unwrap_or_default(), title(list));
    let id = lang::indonesian();
    Ok(match wish {
        Wish::Add(_, thing) => {
            things.push(thing.clone());
            let said = if id { format!("Sudah saya tulis di {name}: {thing}.") } else { format!("Added to {name}: {thing}.") };
            (Some(with(text, list, &things)), said)
        }
        Wish::Remove(_, thing) => {
            let wanted = thing.to_lowercase();
            let exact = things.iter().position(|t| t.to_lowercase() == wanted);
            let near: Vec<usize> = (0..things.len()).filter(|&i| things[i].to_lowercase().contains(&wanted)).collect();
            let Some(at) = exact.or((near.len() == 1).then(|| near[0])) else {
                return Err(match (near.is_empty(), id) {
                    (true, true) => format!("{thing} tidak ada di {name}, Tuan."),
                    (true, false) => format!("{thing} is not on {name}, sir."),
                    (false, true) => format!("Ada beberapa yang cocok dengan {thing} di {name}. Yang mana, Tuan?"),
                    (false, false) => format!("Several things on {name} match {thing}. Which one, sir?"),
                });
            };
            let gone = things.remove(at);
            let said = if id { format!("Sudah saya hapus dari {name}: {gone}.") } else { format!("Removed from {name}: {gone}.") };
            (Some(with(text, list, &things)), said)
        }
        Wish::Clear(_) => (Some(with(text, list, &[])), if id { format!("Sudah kosong: {name}.") } else { format!("Emptied {name}.") }),
        Wish::Undo(_) => {
            let before = BEFORE.lock().unwrap().as_ref().map(|text| find(text, list).map(|f| f.0).unwrap_or_default());
            let Some(before) = before.filter(|before| *before != things) else {
                return Err(if id {
                    format!("Tidak ada yang perlu dikembalikan di {name}, Tuan.")
                } else {
                    format!("There is nothing to undo on {name}, sir.")
                });
            };
            let now = if before.is_empty() { lang::pick("empty", "kosong").into() } else { before.join(", ") };
            let said = if id { format!("Sudah seperti semula, {name}: {now}.") } else { format!("As it was before, {name}: {now}.") };
            (Some(with(text, list, &before)), said)
        }
        Wish::Read(_) if things.is_empty() => {
            (None, if id { format!("Belum ada isinya, Tuan: {name}.") } else { format!("There is nothing on {name}, sir.") })
        }
        Wish::Read(_) => {
            (None, if id { format!("Isi {name}: {}.", things.join(", ")) } else { format!("On {name}: {}.", things.join(", ")) })
        }
    })
}

pub fn carry_out(wish: &Wish, confirm: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
    let path = config::root().join("lists.md");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("lists.md cannot be read: {e}")),
    };
    if let Wish::Clear(list) = wish {
        let name = title(list);
        if !confirm(&if lang::indonesian() { format!("Boleh saya kosongkan {name}?") } else { format!("Should I empty {name}?") }) {
            return Err(crate::tools::refused());
        }
    }
    let (new, said) = change(&text, wish)?;
    if let Some(new) = new {
        config::save("lists.md", &new).map_err(|e| format!("lists.md not saved: {e}"))?;
        *BEFORE.lock().unwrap() = Some(text);
    }
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_are_known_by_their_words() {
        let add = |list: &str, thing: &str| Some(Wish::Add(list.into(), thing.into()));
        for (said, wish) in [
            ("Tambahkan susu ke daftar belanja.", add("belanja", "susu")),
            ("Add milk and eggs to my shopping list", add("belanja", "milk and eggs")),
            ("Tolong catat telur di daftar belanja", add("belanja", "telur")),
            ("Catat nomor antrean Budi 27", add("catatan", "nomor antrean Budi 27")),
            ("Take a note: call the bank", add("catatan", "call the bank")),
            ("Hapus susu dari daftar belanja", Some(Wish::Remove("belanja".into(), "susu".into()))),
            ("Apa isi daftar belanja saya?", Some(Wish::Read("belanja".into()))),
            ("What's on my to-do list?", Some(Wish::Read("tugas".into()))),
            ("Bacakan catatan saya", Some(Wish::Read("catatan".into()))),
            ("Kosongkan daftar belanja", Some(Wish::Clear("belanja".into()))),
            ("Kembalikan isi daftar belanja", Some(Wish::Undo("belanja".into()))),
            ("Undo my shopping list", Some(Wish::Undo("belanja".into()))),
        ] {
            assert_eq!(wanted(said), wish, "{said}");
        }
        for said in [
            "Tambahkan volume", "Hapus file ini dari desktop", "Baca layar ini", "Catat halo di notepad", "Apa isi folder skripsi?",
            "Kembalikan ukuran jendela", "catat", "Put it on the table",
        ] {
            assert_eq!(wanted(said), None, "{said}");
        }
    }

    #[test]
    fn an_emptied_list_comes_back() {
        let (full, empty) = ("## belanja\n- susu\n- roti\n\n## tugas\n- bayar\n", "## belanja\n\n## tugas\n- bayar\n- telepon\n");
        let undo = |list: &str| change(empty, &Wish::Undo(list.into()));
        assert!(undo("belanja").is_err(), "nothing was changed yet");
        *BEFORE.lock().unwrap() = Some(full.into());
        assert_eq!(undo("belanja").unwrap().0.unwrap(), "## belanja\n- susu\n- roti\n\n## tugas\n- bayar\n- telepon\n");
        assert!(undo("catatan").is_err());
    }

    #[test]
    fn a_change_leaves_the_other_lists_alone() {
        let start = "## belanja\n- susu\n- telur ayam\n\n## tugas\n- bayar listrik\n";
        let doing = |text: &str, wish: Wish| change(text, &wish).unwrap().0.unwrap();
        let more = doing(start, Wish::Add("belanja".into(), "roti".into()));
        assert_eq!(more, "## belanja\n- susu\n- telur ayam\n- roti\n\n## tugas\n- bayar listrik\n");
        let less = doing(&more, Wish::Remove("belanja".into(), "telur".into()));
        assert_eq!(less, "## belanja\n- susu\n- roti\n\n## tugas\n- bayar listrik\n");
        assert_eq!(doing(&less, Wish::Clear("tugas".into())), "## belanja\n- susu\n- roti\n\n## tugas\n");
        assert_eq!(doing("", Wish::Add("catatan".into(), "Halo dunia".into())), "## catatan\n- Halo dunia\n");
        assert!(change(start, &Wish::Remove("belanja".into(), "kopi".into())).is_err());
    }
}
