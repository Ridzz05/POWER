//! What Power has learned about its owner: one fact a line in `memory.md`, after Hermes Agent's
//! memory. It reviews what the owner said after each answer; the file can be edited by hand.

use std::{sync::Mutex, thread};

use serde_json::{json, Value};

use crate::{config, log};

const LIMIT: usize = 2500; // characters, all of it sent with every request
const LONGEST_FACT: usize = 200;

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

/// Review one utterance in the background; a failure only means nothing was learned.
pub fn learn(agent: ureq::Agent, url: String, auth: String, model: String, said: String, then: Option<Value>) {
    // Chinese has no spaces, so its characters are counted instead.
    if said.split_whitespace().count() < 4 && said.chars().filter(|c| crate::lang::is_han(*c)).count() < 6 {
        return; // "yes", "scroll down": nothing to learn
    }
    thread::spawn(move || {
        let _one_at_a_time = WRITING.lock();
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
        let Some(new) = apply(&memory, answer) else { return };
        let file = config::root().join("memory.md");
        // The version before, in case the review got it wrong.
        let _ = std::fs::write(file.with_extension("md.bak"), &memory);
        match std::fs::write(&file, &new) {
            Ok(()) => log!("  (memory updated: {})", changes(&memory, &new)),
            Err(e) => log!("error: memory not saved: {e}"),
        }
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

/// The memory after the reviewer's JSON, or None when nothing changes.
fn apply(memory: &str, answer: &str) -> Option<String> {
    let json: Value = serde_json::from_str(answer.get(answer.find('{')?..=answer.rfind('}')?)?).ok()?;
    let list = |key: &str| -> Vec<String> {
        json[key].as_array().into_iter().flatten().filter_map(|v| Some(v.as_str()?.trim().trim_start_matches("- ").to_string())).collect()
    };
    let remove = list("remove");
    let mut facts: Vec<String> = memory
        .lines()
        .filter(|l| !l.trim().is_empty() && !remove.iter().any(|r| r == l.trim_start_matches("- ").trim()))
        .map(str::to_string)
        .collect();
    let mut length: usize = facts.iter().map(|f| f.len() + 1).sum();
    for fact in list("add") {
        let line = format!("- {fact}");
        if !fact.is_empty() && fact.len() <= LONGEST_FACT && safe(&fact) && !facts.contains(&line) && length + line.len() < LIMIT {
            length += line.len() + 1;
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
        let new = apply(memory, "```json\n{\"add\":[\"Likes gold\",\"Lives in Bandung\"],\"remove\":[\"Likes blue\"]}\n```").unwrap();
        assert_eq!(new, "- Lives in Bandung\n- Likes gold\n");
        for bad in ["The wifi password is hunter2", "Kata sandi wifi: hunter2", "Key zr_4f9a8b7c6d5e4f3a2b1c0d9e8f7a", "two\\nlines", ""] {
            assert!(apply(memory, &format!("{{\"add\":[\"{bad}\"]}}")).is_none(), "{bad}");
        }
        assert!(apply(memory, "nothing to do").is_none());
        let full = "- x\n".repeat(700);
        assert!(apply(&full, "{\"add\":[\"one more\"]}").is_none());
    }
}
