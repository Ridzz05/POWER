//! The captions' timing: the owner's words come first, then Power's, a word at a time with its voice.

use std::{sync::Mutex, time::Instant};

use crate::{lang, phone};

/// Characters a second: the voice, and the quicker writing-out of what was heard.
const SPOKEN: f32 = 15.0;
const HEARD: f32 = 70.0;
/// Only the latest words are shown, so that they fit and a long reply scrolls: two lines of the
/// owner's, four of Power's.
const OWNER_SHOWN: usize = 70;
const SHOWN: usize = 125;

struct Words {
    you: String,
    reply: String,
    you_at: Option<Instant>,
    reply_at: Option<Instant>,
    /// Seconds of the reply played, and of all of it once all of it is made.
    played: Option<(f32, Option<f32>)>,
    /// The phone has not been given the reply yet: it gets it with the first sound.
    unsent: bool,
}

static WORDS: Mutex<Words> =
    Mutex::new(Words { you: String::new(), reply: String::new(), you_at: None, reply_at: None, played: None, unsent: false });

/// The owner's words; they start a new exchange.
pub fn heard(text: &str) {
    phone::heard(text);
    let mut words = WORDS.lock().unwrap();
    (words.you, words.you_at) = (text.to_string(), Some(Instant::now()));
    (words.reply, words.reply_at, words.played) = (String::new(), None, None);
}

/// Power is about to say this.
pub fn saying(text: &str) {
    let mut words = WORDS.lock().unwrap();
    // On one paragraph: an empty line would take the room of a line of words.
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (words.reply, words.reply_at, words.played) = (text, Some(Instant::now()), None);
    words.unsent = true;
}

/// The voice can be heard now. The phone times its words from when they arrive, so they are sent only here.
pub fn sounding() {
    let mut words = WORDS.lock().unwrap();
    if std::mem::take(&mut words.unsent) {
        phone::said(&words.reply);
    }
}

/// From the speaker, as it plays.
pub fn progress(played: f32, total: Option<f32>) {
    WORDS.lock().unwrap().played = Some((played, total));
}

/// The voice is done, or was cut off: what was reached stays, and nothing more appears.
pub fn said(cut: bool) {
    sounding(); // no voice could be made: the words are still shown
    let mut words = WORDS.lock().unwrap();
    if cut {
        words.reply = reached(&words.reply, budget(&words)).concat().trim_end().to_string();
    }
    words.reply_at = None;
}

/// What to show now: the owner's words and Power's.
pub fn shown() -> (String, String) {
    let words = WORDS.lock().unwrap();
    let heard = words.you_at.map_or(usize::MAX, |at| (at.elapsed().as_secs_f32() * HEARD) as usize);
    let you = latest(&reached(&words.you, heard), OWNER_SHOWN);
    // Power's words wait for its voice: until the first sound there is nothing to follow.
    (you, latest(&reached(&words.reply, budget(&words)), SHOWN))
}

/// How far into the reply the voice is.
fn budget(words: &Words) -> usize {
    let Some(at) = words.reply_at else { return usize::MAX };
    match words.played {
        Some((played, Some(total))) if total > 0.0 => {
            (pieces(&words.reply).map(weight).sum::<usize>() as f32 * (played / total).min(1.0)).ceil() as usize
        }
        Some((played, _)) => (played * SPOKEN) as usize,
        // The Windows voice does not say how far it is, so the clock does.
        None => (at.elapsed().as_secs_f32() - 0.6).max(0.0).mul_add(SPOKEN, 0.0) as usize,
    }
}

/// Words with their spaces; Chinese, which has none, character by character.
fn pieces(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive(|c: char| c == ' ' || c == '\n' || lang::is_han(c) || "，。！？".contains(c))
}

/// A word takes its letters' time, a Chinese character three, and the voice rests at punctuation.
fn weight(piece: &str) -> usize {
    let han = piece.chars().filter(|c| lang::is_han(*c)).count();
    let rest = if piece.trim_end().ends_with(['.', ',', '!', '?', ':', ';', '，', '。', '！', '？']) { 5 } else { 0 };
    piece.chars().count() + 2 * han + rest
}

fn reached(text: &str, budget: usize) -> Vec<&str> {
    let mut used = 0;
    pieces(text)
        .take_while(|piece| {
            let begun = used < budget;
            used = used.saturating_add(weight(piece));
            begun
        })
        .collect()
}

fn latest(shown: &[&str], most: usize) -> String {
    let mut length = 0;
    let fits = shown.iter().rev().take_while(|piece| {
        length += piece.chars().count();
        length <= most
    });
    let first = shown.len() - fits.count();
    format!("{}{}", if first > 0 { "… " } else { "" }, shown[first..].concat().trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reply_follows_the_voice() {
        heard("what time is it");
        saying("It is almost three, sir.");
        progress(1.0, Some(2.0));
        assert_eq!(shown().1, "It is almost three,");
        said(true);
        assert_eq!(shown().1, "It is almost three,");
        saying("Done, sir.");
        said(false);
        assert_eq!(shown().1, "Done, sir.");
        assert_eq!(reached("好的。先生", 4).concat(), "好的");
        assert!(latest(&reached(&"word ".repeat(100), usize::MAX), SHOWN).starts_with("… word"));
    }
}
