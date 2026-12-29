//! Tabs of the browser.

use serde_json::json;

use super::{after, has, words, Command};

/// "Tutup tab browser Smile", "close the Smile tab": the words of the title. "The other tab" is not one.
pub fn titled(text: &str) -> Option<Command> {
    let what = after(text, &["tutup ", "close the ", "close "])?;
    let mut words: Vec<&str> = what.split_whitespace().collect();
    if !matches!(words.first(), Some(&("tab" | "tabnya"))) && words.last() != Some(&"tab") {
        return None;
    }
    let vague = [
        "lain", "lainnya", "semua", "sebelah", "sebelahnya", "pertama", "kedua", "terakhir", "ini", "itu", "tadi", "other", "others",
        "all", "first", "second", "last", "this", "that", "next", "previous",
    ];
    words.retain(|w| !matches!(*w, "tab" | "tabnya" | "browser" | "browsernya" | "yang" | "judulnya" | "di" | "in" | "called" | "named"));
    (!words.is_empty() && !has(&words, &vague)).then(|| ("close_tab", json!({"title": words.join(" ")})))
}

/// "Remove the first and third tab", "tutup tab kedua": their places from the left. Every word must belong.
pub fn numbered(text: &str) -> Option<Command> {
    let words = words(text);
    let has = |list: &[&str]| has(&words, list);
    let (verb, tab) = (["close", "remove", "tutup", "hapus", "buang"], ["tab", "tabs", "tabnya"]);
    let filler = ["the", "and", "dan", "yang", "in", "di", "google", "chrome", "browser", "number", "nomor", "ke", "dong", "saja", "aja"];
    let ordinals = [["first", "pertama"], ["second", "kedua"], ["third", "ketiga"], ["fourth", "keempat"], ["fifth", "kelima"]];
    if !has(&verb) || !has(&tab) {
        return None;
    }
    let mut places = Vec::new();
    for (i, word) in words.iter().enumerate().filter(|(_, w)| ![&verb[..], &tab, &filler].iter().any(|l| l.contains(w))) {
        places.push(match *word {
            "last" | "terakhir" => "last".to_string(),
            _ => match ordinals.iter().position(|o| o.contains(word)) {
                Some(n) => (n + 1).to_string(),
                // "Tab 2" is a place; "2 tabs" is how many.
                None if i > 0 && (tab.contains(&words[i - 1]) || ["number", "nomor", "and", "dan", "ke"].contains(&words[i - 1])) => {
                    word.parse::<u32>().ok()?.to_string()
                }
                None => return None,
            },
        });
    }
    (!places.is_empty()).then(|| ("close_tabs", json!({"which": places.join(",")})))
}

/// "Close all the other tabs": every word must belong to that order, so "don't close them" is not one.
pub fn others(text: &str) -> Option<Command> {
    let words = words(text);
    let has = |list: &[&str]| has(&words, list);
    let (verb, tab, other) = (["close", "tutup"], ["tab", "tabs", "tabnya"], ["other", "another", "others", "lain", "lainnya"]);
    let rest = ["all", "semua", "semuanya", "of", "the", "yang", "saja", "aja", "dong", "in", "di", "google", "chrome"];
    // Without "all", "the other tab" may mean just one of them.
    let wanted = has(&["all", "semua", "semuanya"])
        && has(&verb)
        && has(&tab)
        && has(&other)
        && words.iter().all(|w| [&verb[..], &tab, &other, &rest].iter().any(|l| l.contains(w)));
    wanted.then(|| ("close_other_tabs", json!({})))
}

#[cfg(test)]
mod tests {
    use super::{super::parse, *};

    #[test]
    fn a_tab_is_known_by_its_title() {
        for (said, title) in
            [("Tutup tab browser Smile.", "smile"), ("tutup tab yang mamacita", "mamacita"), ("Close the YouTube tab", "youtube")]
        {
            assert_eq!(parse(said), Some(("close_tab", json!({"title": title}))), "{said}");
        }
        for said in ["Tutup tab lainnya", "close all tabs", "tutup tab sebelah", "Close the other tab"] {
            assert!(parse(said).is_none(), "{said}");
        }
    }

    #[test]
    fn the_other_tabs_are_closed_at_once() {
        for said in ["Close all the other tabs.", "Close all of the another tab", "Tutup semua tab yang lain"] {
            assert_eq!(parse(said), Some(("close_other_tabs", json!({}))), "{said}");
        }
        for said in ["Don't close the other tabs", "Close the tab", "Jangan tutup tab yang lain"] {
            assert_ne!(parse(said).map(|p| p.0), Some("close_other_tabs"), "{said}");
        }
    }

    #[test]
    fn tabs_are_named_by_their_places() {
        for (said, which) in [
            ("Remove the first tab.", "1"),
            ("Tutup tab kedua", "2"),
            ("Close the first and third tab, Peter", "1,3"),
            ("Hapus tab nomor 3 di Google Chrome", "3"),
            ("Close the last tab", "last"),
        ] {
            assert_eq!(parse(said), Some(("close_tabs", json!({"which": which}))), "{said}");
        }
        for neither in [
            "Don't close the first tab", "Close the first two tabs", "Close 2 tabs", "Tutup dua tab", "Close the second to last tab",
            "Close the tab",
        ] {
            assert_ne!(parse(neither).map(|p| p.0), Some("close_tabs"), "{neither}");
        }
    }
}
