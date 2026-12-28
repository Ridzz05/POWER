//! How the owner likes Power: the hologram (colour, sizes, captions, language of what is written) and how long it
//! listens after a reply, kept in `settings.json`.

use std::{
    sync::{Condvar, Mutex},
    time::Duration,
};

use serde_json::{json, Value};

use super::hologram::TINTS;
use crate::{config, lang, log};

/// The orbs, at rest and open, in percent of the designed size.
pub const ORB_RANGE: (u32, u32) = (40, 140);
/// The captions.
pub const TEXT_RANGE: (u32, u32) = (70, 130);
const STEP: u32 = 20;
/// Seconds. A longer window lets any voice in the room give orders.
pub const FOLLOW_UP_MOST: u64 = 300;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    /// An index into TINTS.
    pub tint: usize,
    pub idle: u32,
    pub open: u32,
    pub text: u32,
    pub captions: bool,
    /// Labels and the phone app in Indonesian; None follows POWER_LANGUAGE. What is spoken follows the owner.
    pub indonesian: Option<bool>,
    /// Where the resting orb was dragged to.
    pub at: Option<(i32, i32)>,
    /// Seconds after a reply in which no wake phrase is needed, as last said; None follows POWER_FOLLOW_UP.
    pub follow_up: Option<u64>,
}

const DEFAULT: Look = Look { tint: 0, idle: 100, open: 100, text: 100, captions: true, indonesian: None, at: None, follow_up: None };

static LOOK: Mutex<Look> = Mutex::new(DEFAULT);

/// Counts the changes the settings page shows, so that it can wait for the next one.
static CHANGES: Mutex<u64> = Mutex::new(0);
static CHANGED: Condvar = Condvar::new();

/// The look and its number, as soon as that is not `seen` any more, or after `patience`.
pub fn look_after(seen: Option<u64>, patience: Duration) -> (Look, u64) {
    let changes = CHANGES.lock().unwrap();
    let changes = CHANGED.wait_timeout_while(changes, patience, |now| Some(*now) == seen).unwrap().0;
    (look(), *changes)
}

/// Have the settings page told again, after a change that is not part of the look.
pub fn tell_page() {
    *CHANGES.lock().unwrap() += 1;
    CHANGED.notify_all();
}

/// The colour with this name, in either language.
pub fn tint_named(word: &str) -> Option<&'static str> {
    let word = match word {
        "emas" | "keemasan" | "golden" => "gold",
        "biru" => "blue",
        "merah" => "red",
        "hijau" | "ijo" => "green",
        "ungu" => "purple",
        "putih" => "white",
        other => other,
    };
    TINTS.iter().map(|t| t.0).find(|name| *name == word)
}

pub fn look() -> Look {
    *LOOK.lock().unwrap()
}

impl Look {
    /// The same look with whatever `change` names, kept within limits. Unknown values are ignored.
    fn with(mut self, change: &Value) -> Self {
        let percent = |key: &str, (low, high): (u32, u32)| change[key].as_u64().map(|v| v.clamp(low.into(), high.into()) as u32);
        if let Some(tint) = TINTS.iter().position(|t| change["colour"].as_str() == Some(t.0)) {
            self.tint = tint;
        }
        // "zoom" is what an earlier version wrote for both orbs.
        self.idle = percent("idle", ORB_RANGE).or_else(|| percent("zoom", ORB_RANGE)).unwrap_or(self.idle);
        self.open = percent("open", ORB_RANGE).or_else(|| percent("zoom", ORB_RANGE)).unwrap_or(self.open);
        self.text = percent("text", TEXT_RANGE).unwrap_or(self.text);
        self.captions = change["captions"].as_bool().unwrap_or(self.captions);
        self.indonesian = change["language"].as_str().map(|l| l == "id").or(self.indonesian);
        let pixel = |key: &str| change[key].as_i64().map(|v| v as i32);
        self.at = pixel("x").zip(pixel("y")).or(self.at);
        self.follow_up = change["follow_up"].as_u64().map(|s| s.min(FOLLOW_UP_MOST)).or(self.follow_up);
        self
    }

    pub fn indonesian(&self) -> bool {
        self.indonesian.unwrap_or_else(lang::indonesian_enabled)
    }

    pub fn json(&self) -> Value {
        let mut json =
            json!({"colour": TINTS[self.tint].0, "idle": self.idle, "open": self.open, "text": self.text, "captions": self.captions});
        if let Some(indonesian) = self.indonesian {
            json["language"] = if indonesian { "id" } else { "en" }.into();
        }
        if let Some((x, y)) = self.at {
            (json["x"], json["y"]) = (x.into(), y.into());
        }
        if let Some(seconds) = self.follow_up {
            json["follow_up"] = seconds.into();
        }
        json
    }
}

pub fn restore() {
    let text = std::fs::read_to_string(config::root().join("settings.json")).unwrap_or_default();
    *LOOK.lock().unwrap() = DEFAULT.with(&serde_json::from_str(&text).unwrap_or_default());
}

fn keep(look: Look) {
    let before = std::mem::replace(&mut *LOOK.lock().unwrap(), look);
    // Where the orb stands is not on the page, and changes with every step while it is dragged.
    if (Look { at: None, ..before }) != (Look { at: None, ..look }) {
        tell_page();
    }
    crate::phone::tint(super::orb_colour());
    crate::phone::language(look.indonesian());
    if let Err(e) = std::fs::write(config::root().join("settings.json"), format!("{:#}\n", look.json())) {
        log!("error: settings not saved: {e}");
    }
}

pub fn moved(x: i32, y: i32) {
    keep(Look { at: Some((x, y)), ..look() });
}

/// Apply part of a look, from the settings page.
pub fn apply(change: &Value) {
    keep(look().with(change));
}

/// "bigger", "smaller" or the name of a colour, as spoken.
fn spoken(look: Look, to: &str) -> Result<Look, String> {
    Ok(match to {
        "bigger" => look.with(&json!({"idle": look.idle + STEP, "open": look.open + STEP})),
        "smaller" => look.with(&json!({"idle": look.idle.saturating_sub(STEP), "open": look.open.saturating_sub(STEP)})),
        "" => return Err(crate::tools::which_colour().into()),
        other => match tint_named(other) {
            Some(name) => look.with(&json!({"colour": name})),
            None if lang::indonesian() => return Err(format!("Orbnya tidak bisa saya buat {other}, Tuan.")),
            None => return Err(format!("I cannot make the orb {other}.")),
        },
    })
}

pub fn adjust(to: &str) -> Result<(), String> {
    keep(spoken(look(), &to.trim().to_lowercase())?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_stay_within_limits() {
        let look = DEFAULT.with(&json!({"colour": "mauve", "idle": 900, "open": 1, "text": "big"}));
        assert_eq!(look, Look { idle: 140, open: 40, ..DEFAULT });
        assert_eq!(DEFAULT.with(&json!({"zoom": 80})), Look { idle: 80, open: 80, ..DEFAULT });
        let small = spoken(spoken(DEFAULT, "smaller").unwrap(), "blue").unwrap();
        assert_eq!((TINTS[small.tint].0, small.idle, small.open), ("blue", 80, 80));
        let indonesian = DEFAULT.with(&json!({"language": "id"}));
        assert!(
            indonesian.indonesian()
                && DEFAULT.with(&indonesian.json()) == indonesian
                && !indonesian.with(&json!({"language": "en"})).indonesian()
        );
        assert!(spoken(DEFAULT, "sideways").is_err());
        let patient = DEFAULT.with(&json!({"follow_up": 900}));
        assert!(patient.follow_up == Some(FOLLOW_UP_MOST) && DEFAULT.with(&patient.json()) == patient);
        assert_eq!(TINTS[spoken(DEFAULT, "ungu").unwrap().tint].0, "purple");
    }

    #[test]
    fn the_page_hears_of_a_change_at_once() {
        let (_, seen) = look_after(None, Duration::ZERO);
        let waiting = std::thread::spawn(move || {
            let started = std::time::Instant::now();
            (look_after(Some(seen), Duration::from_secs(5)).1, started.elapsed())
        });
        std::thread::sleep(Duration::from_millis(50));
        *CHANGES.lock().unwrap() += 1;
        CHANGED.notify_all();
        let (now, waited) = waiting.join().unwrap();
        assert!(now != seen && waited < Duration::from_secs(1), "{waited:?}");
    }
}
