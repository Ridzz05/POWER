//! What Power has learned about its owner: one fact a line in `memory.md`, after Hermes Agent's
//! memory. It reviews what the owner said after each answer; the file can be edited by hand.

use std::{sync::Mutex, thread};

use serde_json::{json, Value};

use crate::{config, log, tools};

const LIMIT: usize = 2500; // characters, all of it sent with every request
const LONGEST_FACT: usize = 200;

static REVIEWING: Mutex<()> = Mutex::new(());
static WRITING: Mutex<()> = Mutex::new(());

const REVIEW: &str = "You keep the long-term memory of a voice assistant. Given the current memory \
and what its owner just said (speech recognition, may contain errors), reply with only JSON \
{\"add\":[],\"remove\":[]}. Add short facts worth knowing weeks from now: who the owner is, their \
preferences, projects, people, corrections of the assistant, things they asked it to remember. \
The recognition often garbles words, and the microphone also hears films, videos and other people: add a fact only when the owner \
clearly states it about themselves or asks you to remember it. A question, a command, a strange name, a half sentence or \
anything that makes little sense is not a fact. When in doubt, add nothing. Remove lines, copied exactly, that are now wrong or that they asked it to forget; merge when the \
memory is nearly full. Never add one-off commands, guesses, passwords, keys or other secrets. \
Both are lists of plain strings: \
{\"add\":[\"Has a brother called Andi\"],\"remove\":[]}. Always add what they ask to be remembered, \
unless it is a secret; otherwise both lists are mostly empty.";

pub fn read() -> String {
    std::fs::read_to_string(config::root().join("memory.md")).unwrap_or_default()
}

fn change(new: impl Fn(&str) -> Option<String>) {
    let _one_at_a_time = WRITING.lock();
    let memory = read();
    let Some(new) = new(&memory) else { return };
    let file = config::root().join("memory.md");
    // The version before, in case the review got it wrong.
    let _ = std::fs::write(file.with_extension("md.bak"), &memory);
    match std::fs::write(&file, &new) {
        Ok(()) => log!("  (memory updated: {})", changes(&memory, &new)),
        Err(e) => log!("error: memory not saved: {e}"),
    }
}

/// The city in a fact about where the owner lives, not where someone else does.
fn lives_in(fact: &str) -> Option<String> {
    let fact = fact.trim_start_matches("- ").to_lowercase();
    let mut words =
        fact.split_whitespace().skip_while(|w| ["the", "owner", "user", "now", "currently", "sekarang", "saya", "i"].contains(w));
    let lives = matches!((words.next()?, words.next()?), ("lives" | "live" | "living", "in") | ("tinggal", "di"));
    lives.then(|| tools::city(&fact)).flatten()
}

/// Where the owner lives.
pub fn home() -> Option<String> {
    read().lines().rev().find(|l| lives_in(l).is_some()).and_then(tools::city)
}

/// "Saya tinggal di Semarang" is kept without the model: a small one says it will remember and then does not.
pub fn note_home(said: &str) {
    if let Some(city) = home_told(said) {
        change(|memory| apply(memory, &json!({"add": [format!("Lives in {city}")]}).to_string(), said));
    }
}

fn home_told(said: &str) -> Option<String> {
    said.split_inclusive(['.', '!', '?', '\n']).filter(|s| !s.ends_with('?')).find_map(|sentence| {
        let lower = sentence.to_ascii_lowercase(); // as long as the sentence, so places in it are the same
        let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).collect();
        // Not a wish, a question or the past.
        if ["kalau", "jika", "if", "dulu", "pernah", "used", "waktu", "ketika", "when", "apakah", "kapan", "ingin", "mau"]
            .iter()
            .any(|w| words.contains(w))
        {
            return None;
        }
        let (start, lead) =
            ["saya tinggal di ", "aku tinggal di ", "rumah saya di ", "i live in "].iter().find_map(|p| Some((lower.find(p)?, p)))?;
        // "Adik saya tinggal di Medan" is about someone else.
        let before = lower[..start].trim_end();
        let own = before.is_empty()
            || before.ends_with([',', ':'])
            || ["sekarang", "power", "bahwa", "ingat", "dan", "jadi", "karena", "now", "that", "and", "remember", "because"]
                .contains(&before.rsplit(' ').next()?);
        // A place has a capital: "dekat kampus" and "lantai dua" are not cities.
        own.then(|| tools::city(&sentence[start + lead.len() - 3..])).flatten().filter(|c| c.starts_with(char::is_uppercase))
    })
}

/// Review one utterance in the background; a failure only means nothing was learned.
pub fn learn(agent: ureq::Agent, url: String, auth: String, model: String, said: String, then: Option<Value>) {
    // Chinese has no spaces, so its characters are counted instead.
    if said.split_whitespace().count() < 4 && said.chars().filter(|c| crate::lang::is_han(*c)).count() < 6 {
        return; // "yes", "scroll down": nothing to learn
    }
    thread::spawn(move || {
        let _one_at_a_time = REVIEWING.lock();
        let memory = read();
        let body = json!({"model": model, "thinking": {"type": "disabled"}, "max_tokens": 300, "messages": [
            {"role": "system", "content": REVIEW},
            {"role": "user", "content": format!("Memory ({} of {LIMIT} characters):\n{memory}\nThe owner said: {said}", memory.len())}
        ]});
        let reply = agent.post(&url).header("Authorization", &auth).send_json(&body).and_then(|mut r| r.body_mut().read_json::<Value>());
        if let Some(then) = then {
            let _ = agent.post(&url).header("Authorization", &auth).send_json(&then);
        }
        let Ok(reply) = reply else { return };
        let answer = reply["choices"][0]["message"]["content"].as_str().unwrap_or_default();
        change(|memory| apply(memory, answer, &said));
    });
}

fn changes(old: &str, new: &str) -> String {
    let missing = |from: &str, sign: &str, of: &str| {
        of.lines().filter(|l| !from.lines().any(|f| f == *l)).map(|l| format!("{sign} {}", l.trim_start_matches("- "))).collect::<Vec<_>>()
    };
    [missing(old, "+", new), missing(new, "forgot:", old)].concat().join("; ")
}

/// Nothing that looks like a secret, and no invisible characters.
fn safe(fact: &str) -> bool {
    let lower = fact.to_lowercase();
    !["password", "kata sandi", "api key", "api_key", "token", "secret"].iter().any(|w| lower.contains(w))
        && !fact.split_whitespace().any(|w| w.len() > 24 && w.chars().any(|c| c.is_ascii_digit()) && !w.starts_with("http"))
        && !fact.chars().any(|c| {
            c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{feff}')
        })
}

/// Whether `said` can be a reason to drop `fact`: it asks to forget, or it is about the same thing.
fn concerns(said: &str, fact: &str) -> bool {
    let (said, fact) = (said.to_lowercase(), fact.to_lowercase());
    ["lupa", "hapus", "forget", "delete", "remove"].iter().any(|w| said.contains(w))
        || said.split(|c: char| !c.is_alphanumeric()).any(|w| w.chars().count() > 3 && fact.contains(w))
        || crate::lang::has_han(&said)
}

/// The memory after the reviewer's JSON, or None when nothing changes.
fn apply(memory: &str, answer: &str, said: &str) -> Option<String> {
    let json: Value = serde_json::from_str(answer.get(answer.find('{')?..=answer.rfind('}')?)?).ok()?;
    let list = |key: &str| -> Vec<String> {
        json[key].as_array().into_iter().flatten().filter_map(|v| Some(v.as_str()?.trim().trim_start_matches("- ").to_string())).collect()
    };
    let (add, mut remove) = (list("add"), list("remove"));
    // A small model now and then drops a fact because of an unrelated command.
    remove.retain(|fact| !add.is_empty() || concerns(said, fact));
    let mut facts: Vec<String> = memory
        .lines()
        .filter(|l| !l.trim().is_empty() && !remove.iter().any(|r| r == l.trim_start_matches("- ").trim()))
        .map(str::to_string)
        .collect();
    for fact in add {
        let line = format!("- {fact}");
        if safe(&fact) && lives_in(&fact).is_some() {
            facts.retain(|f| *f == line || lives_in(f).is_none()); // one home at a time
        }
        let length: usize = facts.iter().map(|f| f.len() + 1).sum();
        if !fact.is_empty() && fact.len() <= LONGEST_FACT && safe(&fact) && !facts.contains(&line) && length + line.len() < LIMIT {
            facts.push(line);
        }
    }
    let new = facts.iter().map(|f| format!("{f}\n")).collect::<String>();
    (new != memory).then_some(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts_are_added_removed_and_screened() {
        let memory = "- Likes blue\n- Lives in Bandung\n";
        let new = apply(memory, "```json\n{\"add\":[\"Likes gold\",\"Lives in Bandung\"],\"remove\":[\"Likes blue\"]}\n```", "").unwrap();
        assert_eq!(new, "- Lives in Bandung\n- Likes gold\n");
        for bad in ["The wifi password is hunter2", "Kata sandi wifi: hunter2", "Key zr_4f9a8b7c6d5e4f3a2b1c0d9e8f7a", "two\\nlines", ""] {
            assert!(apply(memory, &format!("{{\"add\":[\"{bad}\"]}}"), "").is_none(), "{bad}");
        }
        assert!(apply(memory, "nothing to do", "").is_none());
        let full = "- x\n".repeat(700);
        assert!(apply(&full, "{\"add\":[\"one more\"]}", "").is_none());
    }

    #[test]
    fn the_home_is_kept_and_follows_a_move() {
        for (said, city) in [
            ("saya tinggal di Semarang.", Some("Semarang")),
            ("Halo Power. Saya tinggal di kota Semarang sama istri saya.", Some("Semarang")),
            ("Rumah saya di Jakarta Selatan", Some("Jakarta Selatan")),
            ("I live in New York.", Some("New York")),
            ("kamu ingat saya tinggal di mana?", None),
            ("Saya tinggal di Semarang?", None),
            ("Kalau saya tinggal di Bali enak ya", None),
            ("Dulu saya tinggal di Medan", None),
            ("Saya tinggal di rumah saja hari ini", None),
            ("saya tinggal di dekat kampus", None),
            ("Aku tinggal di lantai dua", None),
            ("Saya tinggal di pinggir kota", None),
            ("Adik saya tinggal di Medan", None),
            ("Ingat, sekarang saya tinggal di Bandung", Some("Bandung")),
        ] {
            assert_eq!(home_told(said).as_deref(), city, "{said}");
        }
        let moved =
            apply("- Tinggal di Semarang\n- Has a brother who lives in Medan\n", "{\"add\":[\"Now lives in Jakarta\"]}", "").unwrap();
        assert_eq!(moved, "- Has a brother who lives in Medan\n- Now lives in Jakarta\n");
    }

    #[test]
    fn an_unrelated_command_forgets_nothing() {
        let (memory, drop) = ("- Uses Brave browser\n", "{\"add\":[],\"remove\":[\"Uses Brave browser\"]}");
        assert!(apply(memory, drop, "tutup noppet saya, Power.").is_none());
        assert!(apply(memory, drop, "Lupakan itu").is_some() && apply(memory, drop, "Saya tidak pakai Brave lagi").is_some());
    }
}
