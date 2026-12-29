//! How loud it is, and how bright the screen.

use serde_json::{json, Value};

use super::Command;
use crate::tools;

/// A level or a step, of the volume or of the brightness.
pub fn amount(text: &str) -> Option<Command> {
    let volume = ["volume", "volumenya", "suara", "suaranya"];
    let brightness = ["kecerahan", "kecerahannya", "kecerahan layar", "brightness", "layar", "layarnya", "screen", "terang"];
    let level = level_wanted(text, &volume).map(|percent| ("volume", json!({"percent": percent})));
    let sound = level.or_else(|| Some(("volume_by", json!({"step": step_wanted(text, &volume)?}))));
    if sound.is_some() || !["cerah", "bright", "terang"].iter().any(|w| text.contains(w)) {
        return sound;
    }
    let level = level_wanted(text, &brightness).map(|percent| ("brightness", json!({"percent": percent})));
    level.or_else(|| Some(("brightness", json!({"step": step_wanted(text, &brightness)?}))))
}

/// Louder, softer or silent, the PC or one app that is running.
pub fn volume(text: &str) -> Option<Command> {
    if let Some(action) = volume_wanted(text) {
        return Some(("media", json!({"action": action})));
    }
    let (app, mut change) = app_volume_wanted(text).filter(|(app, _)| tools::is_running(app))?;
    change["app"] = json!(app);
    Some(("app_volume", change))
}

/// "besarkan volume", "kecilin suaranya": the volume key for a verb and a word for the sound.
fn volume_wanted(text: &str) -> Option<&'static str> {
    let (verb, what) = text.split_once(' ')?;
    if !["suara", "suaranya", "volume", "volumenya", "suara musiknya", "suara videonya"].contains(&what) {
        return None;
    }
    match verb {
        "besarkan" | "keraskan" | "naikkan" | "tambah" | "tambahkan" | "tinggikan" | "perbesar" | "naikin" | "kerasin" | "gedein"
        | "besarin" => Some("volume_up"),
        "kecilkan" | "pelankan" | "turunkan" | "kurangi" | "rendahkan" | "perkecil" | "turunin" | "kecilin" | "pelanin" | "kurangin" => {
            Some("volume_down")
        }
        "matikan" | "senyapkan" | "bisukan" | "matiin" | "hilangkan" => Some("mute"),
        "nyalakan" | "hidupkan" | "nyalain" => Some("unmute"),
        _ => None,
    }
}

/// "Volume 50", "atur suaranya ke 30 persen", "set the volume to half": the percentage. Every other word must be one that
/// goes with it, and "up" or "down" needs a "to": "naikkan volume 10" is a step, not a level.
fn level_wanted(text: &str, names: &[&str]) -> Option<u64> {
    let text = text.replace('%', " ");
    let mut words: Vec<&str> = text.split_whitespace().collect();
    let count = words.len();
    words.retain(|w| !names.contains(w));
    let level = |w: &str| match w {
        "setengah" | "separuh" | "half" => Some(50),
        "maksimal" | "maksimum" | "penuh" | "max" | "maximum" | "full" => Some(100),
        "minimal" | "minimum" | "nol" | "zero" => Some(0),
        digits => digits.parse().ok().filter(|n| *n <= 100),
    };
    let to = ["ke", "jadi", "menjadi", "to", "at"];
    let step =
        ["naikkan", "naikin", "turunkan", "turunin", "tambah", "kurangi", "raise", "lower", "increase", "decrease", "turn", "up", "down"];
    let about = [
        "atur", "aturkan", "set", "setel", "ubah", "ganti", "buat", "bikin", "change", "make", "put", "the", "my", "persen", "percent",
        "sampai", "di",
    ];
    let levels: Vec<u64> = words.iter().filter_map(|w| level(w)).collect();
    let fits = words.iter().all(|w| level(w).is_some() || to.contains(w) || step.contains(w) || about.contains(w));
    let steps = words.iter().any(|w| step.contains(w)) && !words.iter().any(|w| to.contains(w));
    (words.len() < count && fits && !steps && levels.len() == 1).then(|| levels[0])
}

/// "Naikkan volume 10", "turn the volume down by 20": how far up, or down below zero. Every other word must go with it, and
/// "ke" or "to" makes it a level.
fn step_wanted(text: &str, names: &[&str]) -> Option<i64> {
    let text = text.replace('%', " ");
    let (mut named, mut way, mut step) = (false, None::<i64>, None::<i64>);
    for word in text.split_whitespace() {
        let sign = match word {
            "naikkan" | "naikin" | "tambah" | "tambahkan" | "raise" | "increase" | "up" => 1,
            "turunkan" | "turunin" | "kurangi" | "kurangin" | "lower" | "decrease" | "reduce" | "down" => -1,
            "turn" | "the" | "my" | "by" | "sebesar" | "sebanyak" | "persen" | "percent" => continue,
            _ if names.contains(&word) => {
                named = true;
                continue;
            }
            digits => {
                let n = digits.parse().ok().filter(|n| (1..=100).contains(n))?;
                if step.replace(n).is_some() {
                    return None;
                }
                continue;
            }
        };
        if way.replace(sign).is_some() {
            return None;
        }
    }
    named.then_some(way? * step?)
}

/// "Kecilkan Spotify", "turn Chrome down to 20", "bisukan Word": the volume of one app. One run of words is left over, its name.
fn app_volume_wanted(text: &str) -> Option<(String, Value)> {
    let percent = text.contains('%') || text.contains(" persen") || text.contains(" percent");
    let text = text.replace('%', " ").replace("'s ", " ");
    let (mut way, mut to, mut sound, mut level) = (None::<i64>, false, false, None::<i64>);
    let (mut mute, mut off, mut on) = (None, false, false);
    let mut name: Vec<(usize, &str)> = Vec::new();
    for (at, word) in text.split_whitespace().enumerate() {
        match word {
            "naikkan" | "naikin" | "keraskan" | "kerasin" | "besarkan" | "besarin" | "gedein" | "tambah" | "tambahkan" | "raise"
            | "increase" | "up" | "louder" => way = Some(1),
            "turunkan" | "turunin" | "kecilkan" | "kecilin" | "pelankan" | "pelanin" | "kurangi" | "kurangin" | "lower" | "decrease"
            | "reduce" | "down" | "quieter" => way = Some(-1),
            "mute" | "bisukan" | "senyapkan" => mute = Some(true),
            "unmute" => mute = Some(false),
            "matikan" | "matiin" | "off" => off = true,
            "nyalakan" | "nyalain" | "hidupkan" | "on" => on = true,
            "suara" | "suaranya" | "volume" | "volumenya" | "sound" => sound = true,
            "ke" | "jadi" | "menjadi" | "to" | "at" => to = true,
            "turn" | "set" | "make" | "the" | "of" | "by" | "atur" | "ubah" | "buat" | "sebesar" | "persen" | "percent" | "aplikasi"
            | "di" => {}
            _ => match word.parse().ok().filter(|n| (0..=100).contains(n)) {
                Some(_) if level.is_some() => return None,
                Some(n) => level = Some(n),
                None => name.push((at, word)),
            },
        }
    }
    let whole = name.first()?.0 + name.len() == name.last()?.0 + 1;
    // "Matikan Spotify" closes it; only its sound is muted.
    let mute = mute.or((sound && off != on && way.is_none()).then_some(off).filter(|_| off || on));
    let change = match (mute, way, level) {
        (Some(mute), None, None) => json!({"mute": mute}),
        (None, Some(way), None) if !off && !on => json!({"step": way * 10}),
        (None, Some(way), Some(n)) if !to => json!({"step": way * n}),
        // "Set the timer to 30" is not about sound.
        (None, way, Some(n)) if way.is_some() || sound || percent => json!({"percent": n}),
        _ => return None,
    };
    whole.then(|| (name.iter().map(|(_, word)| *word).collect::<Vec<_>>().join(" "), change))
}

#[cfg(test)]
mod tests {
    use super::{super::parse, *};

    #[test]
    fn a_level_is_told_from_a_step() {
        for (said, percent) in [
            ("Volume 50%.", 50),
            ("Atur volume ke 30 persen", 30),
            ("Naikkan suaranya jadi 80", 80),
            ("Set the volume to half", 50),
            ("Volume maksimal", 100),
        ] {
            assert_eq!(parse(said), Some(("volume", json!({"percent": percent}))), "{said}");
        }
        for (said, step) in
            [("Naikkan volume 10", 10), ("Turunkan suaranya 25 persen", -25), ("Turn the volume up by 30%.", 30), ("volume down 5", -5)]
        {
            assert_eq!(parse(said), Some(("volume_by", json!({"step": step}))), "{said}");
        }
        for said in ["Naikkan volume 10 20", "Naikkan volume 0", "Turunkan harga 10 persen", "naikkan volume ke 200"] {
            assert_ne!(parse(said).map(|p| p.0), Some("volume_by"), "{said}");
        }
        for (said, args) in [
            ("Kecerahan layar 40 persen", json!({"percent": 40})),
            ("Set the brightness to 70%", json!({"percent": 70})),
            ("Redupkan layarnya", json!({"step": -20})),
            ("Naikkan kecerahan layar 15 persen", json!({"step": 15})),
            ("Decrease the brightness by 30%", json!({"step": -30})),
        ] {
            assert_eq!(parse(said), Some(("brightness", args)), "{said}");
        }
        for said in ["naikkan volume 10", "volume 500", "volume kubus 3 meter", "putar musik 50 volume"] {
            assert!(parse(said).is_none_or(|p| p.0 != "volume"), "{said}");
        }
    }

    #[test]
    fn one_app_is_made_quieter() {
        for (said, app, change) in [
            ("kecilkan spotify", "spotify", json!({"step": -10})),
            ("turn spotify down", "spotify", json!({"step": -10})),
            ("turn up google chrome", "google chrome", json!({"step": 10})),
            ("naikkan volume spotify 15", "spotify", json!({"step": 15})),
            ("kecilkan suara chrome ke 20 persen", "chrome", json!({"percent": 20})),
            ("volume spotify 30", "spotify", json!({"percent": 30})),
            ("set spotify's volume to 0%", "spotify", json!({"percent": 0})),
            ("bisukan browser", "browser", json!({"mute": true})),
            ("unmute discord", "discord", json!({"mute": false})),
            ("matikan suara spotify", "spotify", json!({"mute": true})),
            ("nyalakan suara spotify", "spotify", json!({"mute": false})),
            ("turn off the sound of spotify", "spotify", json!({"mute": true})),
        ] {
            assert_eq!(app_volume_wanted(said), Some((app.into(), change)), "{said}");
        }
        for said in [
            "matikan spotify", "turn off spotify", "set timer to 30", "kecilkan suaranya", "volume 50", "volume spotify",
            "volume spotify 30 40", "chrome kecilkan spotify",
        ] {
            assert_eq!(app_volume_wanted(said), None, "{said}");
        }
        // No such app is running: the model's.
        assert!(parse("Kecilkan api kompornya").is_none() && parse("Turn down the job offer").is_none());
    }
}
