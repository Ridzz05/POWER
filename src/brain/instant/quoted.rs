//! Commands that carry the owner's own words: what to play, search for, click or type.

use serde_json::json;

use super::Command;
use crate::tools;

const YOUTUBE: &str = "https://www.youtube.com/results?search_query=";
const GOOGLE: &str = "https://www.google.com/search?q=";

pub fn wanted(text: &str, original: &str) -> Option<Command> {
    let rest = |lead: &str| as_said(text, original, lead);
    let any = |leads: &[&str]| leads.iter().find_map(|lead| rest(lead));
    if let Some(what) = song(text, &rest) {
        return Some(("play", json!({"what": what})));
    }
    if let Some(address) = search_page(text, &rest) {
        return Some(("open", json!({"target": address})));
    }
    if let Some(query) = any(&["search for ", "google ", "cari di google ", "cari di internet "]) {
        return Some(("web_search", json!({"query": query})));
    }
    let twice = [
        "double click on ", "double click ", "double-click on ", "double-click ", "klik dua kali ", "klik 2 kali ", "klik ganda ",
        "double klik ", "dobel klik ",
    ];
    if let Some(target) = any(&twice) {
        return Some(("double_click", json!({"target": target})));
    }
    // "klik ikon GIMP dua kali": the model sorts out the words around the name.
    if text.ends_with(" dua kali") || text.ends_with(" twice") {
        return None;
    }
    if let Some(target) = any(&["click on ", "click ", "klik "]) {
        return Some(("click", json!({"target": target})));
    }
    any(&["type ", "ketik "]).map(|text| ("type_text", json!({"text": text}))).or_else(|| super::windows::app(text))
}

/// The words after the command, with their original capitals.
fn as_said(text: &str, original: &str, lead: &str) -> Option<String> {
    let found = text.strip_prefix(lead)?;
    let at = original.to_lowercase().rfind(found)?;
    // To the end: "ya", "lagi" or "Power" at the end belong to what is typed, searched or clicked.
    Some(original.get(at..).unwrap_or(found).to_string())
}

/// "Cari resep rendang di YouTube", "search YouTube for cats": the page with the results.
fn search_page(text: &str, rest: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    for (place, results) in [(" on youtube", YOUTUBE), (" di youtube", YOUTUBE), (" di google", GOOGLE), (" di internet", GOOGLE)] {
        let Some(short) = text.strip_suffix(place) else { continue };
        let lead = ["search for ", "carikan saya ", "carikan ", "cariin ", "cari "].iter().find(|lead| short.starts_with(**lead));
        if let Some(what) = lead.and_then(|lead| rest(lead)) {
            let end = what.to_lowercase().rfind(place)?;
            return Some(format!("{results}{}", tools::encode(what.get(..end)?)));
        }
    }
    let leads = [
        "search youtube for ", "open youtube and search for ", "open youtube and search ", "open youtube and type ", "cari di youtube ",
        "buka youtube dan cari ",
    ];
    let what = leads.iter().find_map(|lead| rest(lead))?;
    Some(format!("{YOUTUBE}{}", tools::encode(what.trim_matches(['"', '\'']))))
}

/// "Putar lagu Smile", "ganti lagunya ke Kangen", "play cat videos on YouTube": what to play.
fn song(text: &str, rest: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    // "Putar lagu yang di layar", "play the next song": not a title.
    let pointed =
        ["layar", "screen", "ini", "itu", "tadi", "berikutnya", "selanjutnya", "sebelumnya", "this", "that", "next", "previous", "kedua"];
    if text.split(' ').any(|w| pointed.contains(&w)) {
        return None;
    }
    let songs = [
        "putar lagu ", "putarkan lagu ", "putarkan saya lagu ", "putarin lagu ", "mainkan lagu ", "setel lagu ", "setelkan lagu ",
        "setelin lagu ", "buka lagu ", "ganti lagunya ke ", "ganti lagunya jadi ", "ganti lagu ke ", "ganti musik ke ",
        "ganti musiknya ke ", "play the song ", "play song ", "play a song called ", "play music named ", "play music called ",
        "play music by ",
    ];
    // "Musik santai" keeps its first word: it is a kind of music, not a title.
    let kind =
        ["putar musik ", "putarkan musik ", "putarin musik ", "setel musik ", "mainkan musik "].iter().any(|lead| text.starts_with(lead));
    let placed = kind || [" di youtube", " on youtube"].iter().any(|place| text.ends_with(place));
    let anything = ["putar ", "putarkan ", "putarin ", "setel ", "mainkan ", "play "];
    let lead = songs.iter().chain(anything.iter().filter(|_| placed)).find(|lead| text.starts_with(**lead))?;
    let mut what = rest(lead)?;
    while let Some(tail) = [" di youtube", " on youtube", " power", " peter", " dong", " ya", " tuan", " please"]
        .iter()
        .find(|tail| what.to_lowercase().trim_end_matches(',').ends_with(**tail))
    {
        what.truncate(what.trim_end_matches(',').len() - tail.len());
    }
    Some(what.trim_end_matches(',').to_string()).filter(|w| !w.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{super::parse, *};

    #[test]
    fn what_was_named_is_played_searched_and_clicked() {
        assert_eq!(parse("Ganti musik ke Mamacita."), Some(("play", json!({"what": "Mamacita"}))));
        assert_eq!(parse("Click on the Subscribe button.").unwrap().1["target"], "the Subscribe button");
        assert!(parse("Open YouTube and search for cats").unwrap().1["target"].as_str().unwrap().ends_with("=cats"));
        let youtube = parse("Could you please open YouTube and type \"SpongeBob\"?").unwrap();
        assert_eq!(youtube.1["target"], "https://www.youtube.com/results?search_query=SpongeBob");
        assert_eq!(parse("Klik tombol Subscribe").unwrap().1["target"], "tombol Subscribe");
        assert!(parse("Buka YouTube dan cari kucing lucu").unwrap().1["target"].as_str().unwrap().ends_with("=kucing%20lucu"));
        assert_eq!(parse("Search for SpongeBob movies").unwrap().1["query"], "SpongeBob movies");
    }

    #[test]
    fn what_is_typed_or_searched_keeps_its_last_words() {
        for (said, key, what) in [
            ("Ketik saya akan datang lagi.", "text", "saya akan datang lagi"),
            ("ketik terima kasih ya Tuan", "text", "terima kasih ya Tuan"),
            ("Type I will call you now", "text", "I will call you now"),
            ("Search for The Power", "query", "The Power"),
        ] {
            assert_eq!(parse(said).unwrap().1[key], what, "{said}");
        }
    }
}
