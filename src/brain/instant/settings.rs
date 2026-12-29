//! What is asked of Power itself: its look, its language, bypass mode, how long it goes on listening, and its phone.

use serde_json::json;

use super::{has, words, Command};
use crate::{tools, widget::tint_named};

/// "change color to blue", "ganti warnanya ke biru dong", "perkecil orbnya": what the orb should become, or "" for a
/// colour that was not understood. Every word has to be one of these, but for a colour heard slightly wrong.
pub fn look(text: &str) -> Option<Command> {
    look_wanted(text).map(|to| ("appearance", json!({"change": to})))
}

fn look_wanted(text: &str) -> Option<&'static str> {
    const VERBS: &[&str] = &[
        "change", "make", "turn", "turns", "switch", "set", "ganti", "gantikan", "gantiin", "gantilah", "diganti", "ubah", "ubahlah",
        "ubahkan", "ubahin", "rubah", "diubah", "berubah", "jadikan", "jadiin", "jadilah", "buat", "buatkan", "bikin", "bikinin", "pakai",
    ];
    const COLOUR: &[&str] = &["color", "colour", "warna", "warnanya", "warnamu"];
    // "Orang" and "orp" are what whisper makes of "orb" in an Indonesian sentence.
    const ORB: &[&str] = &[
        "orb", "orbs", "orbnya", "orbmu", "orp", "orpnya", "orang", "orangnya", "hologram", "hologramnya", "hologrammu", "yourself",
        "dirimu",
    ];
    const LINKS: &[&str] = &["to", "the", "your", "into", "a", "ke", "jadi", "menjadi", "dengan", "lebih", "itu", "ini", "power", "kamu"];
    const BIGGER: &[&str] = &["bigger", "larger", "besar", "besarkan", "perbesar", "besarin", "gede", "gedein"];
    const SMALLER: &[&str] = &["smaller", "kecil", "kecilkan", "perkecil", "kecilin"];
    let text = text.replace("kewarna", "ke warna");
    let words: Vec<&str> = text.split_whitespace().collect();
    let has = |list: &[&str]| has(&words, list);
    let known = |w: &&&str| VERBS.contains(w) || COLOUR.contains(w) || ORB.contains(w) || LINKS.contains(w);
    let rest: Vec<&str> = words.iter().filter(|w| !known(w)).copied().collect();
    // "Biru." alone answers "which colour?".
    let [to] = rest[..] else {
        return (rest.is_empty() && has(VERBS) && has(COLOUR)).then_some("");
    };
    // "Perkecil kamu" is the orb too, and is also heard as "berkecil".
    if (has(ORB) || words.contains(&"kamu")) && !has(COLOUR) {
        let fits = |list: &[&str]| list.iter().any(|w| *w == to || w.len() > 6 && one_letter_apart(w, to));
        if fits(BIGGER) {
            return Some("bigger");
        } else if fits(SMALLER) {
            return Some("smaller");
        }
    }
    if let Some(name) = tint_named(to) {
        return (words.len() == 1 || has(VERBS) || has(COLOUR)).then_some(name);
    }
    if !(has(VERBS) && has(COLOUR)) {
        return None;
    }
    let near = |name: &&&str| one_letter_apart(name, to);
    let names = ["gold", "blue", "red", "green", "purple", "white", "emas", "biru", "merah", "hijau", "ungu", "putih"];
    Some(names.iter().find(near).and_then(|name| tint_named(name)).unwrap_or(""))
}

/// Equal but for one letter that is wrong, missing or too many: "mas" for "emas", "cold" for "gold".
fn one_letter_apart(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let same = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    let (a, b) = (&a[same..], &b[same..]);
    a.len() + b.len() > 0 && (a.get(1..) == b.get(1..) && !a.is_empty() || a.get(1..) == Some(b) || b.get(1..) == Some(a))
}

/// "Ganti ke bahasa Inggris", "switch your settings to Indonesian": the language of what Power writes. Every word has to
/// be one of these: "ubah teks ini ke bahasa Inggris" is a translation.
pub fn language(text: &str) -> Option<Command> {
    const VERBS: &[&str] = &[
        "change", "switch", "set", "use", "ganti", "gantikan", "gantiin", "ubah", "ubahlah", "ubahin", "rubah", "berubah", "jadikan",
        "jadiin", "pakai", "gunakan", "pindah",
    ];
    const LINKS: &[&str] = &[
        "to", "the", "your", "in", "language", "setting", "settings", "ke", "jadi", "menjadi", "dengan", "bahasa", "bahasanya", "bahasamu",
        "setelan", "setelannya", "pengaturan", "pengaturannya", "settingnya", "power", "kamu", "dirimu",
    ];
    let text = text.replace("kebahasa", "ke bahasa");
    let mut words: Vec<&str> = text.split_whitespace().collect();
    let has_verb = words.iter().any(|w| VERBS.contains(w));
    words.retain(|w| !VERBS.contains(w) && !LINKS.contains(w));
    match words[..] {
        ["english" | "inggris"] if has_verb => Some(("language", json!({"to": "en"}))),
        ["indonesian" | "indonesia"] if has_verb => Some(("language", json!({"to": "id"}))),
        _ => None,
    }
}

/// "Buka QR", "hubungkan HP saya", "pair my phone": the code the phone scans.
pub fn pairing(text: &str) -> Option<Command> {
    let words = words(text);
    let has = |list: &[&str]| has(&words, list);
    let phone = has(&["hp", "hpku", "ponsel", "handphone", "phone", "android", "smartphone"]);
    let show = has(&["buka", "tampilkan", "munculkan", "tunjukkan", "perlihatkan", "kasih", "lihat", "show", "open", "display", "scan"]);
    let join = has(&[
        "hubungkan", "sambungkan", "sambungin", "hubungin", "penyambungan", "penghubungan", "pasangkan", "pairing", "pair", "connect",
        "link", "menghubungkan", "menyambungkan",
    ]);
    // Someone else's code, or a question for the model.
    let other = has(&[
        "whatsapp", "wa", "bluetooth", "wifi", "youtube", "kabel", "usb", "cari", "search", "buat", "bikin", "create", "make", "jangan",
        "matikan", "putuskan", "kenapa", "mengapa", "why", "apa", "what", "speaker", "headset", "earphone",
    ]);
    let code = has(&["qr", "barcode"]) && (show || join || phone) || join && phone || show && has(&["pairing"]);
    (words.len() <= 10 && !other && code).then(|| ("pair_phone", json!({})))
}

/// "Set the follow-up to 45 seconds", "durasi dengarnya jadi satu menit": how long Power should go on listening
/// after a reply, in seconds. Every word must belong to that order, so a reminder to "follow up" is not one.
pub fn follow_up_wanted(request: &str) -> Option<u64> {
    const FILLER: &[&str] = &[
        "set", "change", "make", "turn", "put", "to", "the", "a", "of", "for", "my", "your", "can", "you", "please", "power", "peter",
        "tolong", "coba", "bisa", "kamu", "dong", "ya", "bung", "atur", "ubah", "ganti", "setel", "buat", "bikin", "jadi", "jadikan",
        "menjadi", "ke", "selama", "kita", "follow", "up", "followup", "listen", "listening", "dengar", "dengerin", "duration", "durasi",
        "time", "waktu", "window", "jeda", "lama",
    ];
    let text = request.to_lowercase().replace(['.', '!', '?', ',', '-'], " ");
    let words: Vec<&str> = text.split_whitespace().map(|w| w.strip_suffix("nya").unwrap_or(w)).collect();
    let has = |list: &[&str]| has(&words, list);
    let listening = has(&["dengar", "dengerin", "listen", "listening"]) && has(&["durasi", "duration", "jeda", "waktu", "time", "window"]);
    if !listening && !has(&["follow", "followup"]) {
        return None;
    }
    let (mut number, mut unit) = (None::<f64>, 1.0);
    let mut off = false;
    for &word in &words {
        let tens = ["twenty", "thirty", "forty", "fifty", "sixty"].iter().position(|w| *w == word);
        match word {
            "detik" | "second" | "seconds" | "sec" => unit = 1.0,
            "menit" | "minute" | "minutes" => unit = 60.0,
            "puluh" => number = Some(number? * 10.0),
            "matikan" | "off" => off = true,
            _ if FILLER.contains(&word) => {}
            // "Forty five" and "tiga puluh lima" add up.
            _ => {
                let said = tens.map(|t| (t + 2) as f64 * 10.0).or_else(|| tools::answers::number(word, true))?;
                number = Some(match number {
                    Some(before) if before >= 20.0 && said < 10.0 => before + said,
                    Some(_) => return None,
                    None => said,
                });
            }
        }
    }
    match number {
        Some(n) => Some((n * unit).round() as u64),
        None => off.then_some(0),
    }
}

/// "Aktifkan mode bypass" and back. Every word of a request to turn it on must be one that asks for it, so that
/// talk about it ("jangan aktifkan mode bypass", "apa itu mode bypass") changes nothing; turning it off is freer.
pub fn bypass_wanted(request: &str) -> Option<bool> {
    let mut text = request.to_lowercase().replace(['.', '!', '?', ',', '-'], " ");
    for heard in ["by pass", "bye pass", "buy pass", "bay pass", "bay bus", "by bass", "baypass", "baipas", "vipass", "bipass", "bypas "] {
        text = text.replace(heard, if heard.ends_with(' ') { "bypass " } else { "bypass" });
    }
    let idle = [
        "power", "peter", "bung", "tuan", "sir", "hey", "halo", "oke", "ok", "okay", "please", "tolong", "coba", "mohon", "dong", "ya",
        "deh", "aja", "saja", "lah", "sekarang", "now", "bisa", "bisakah", "kamu", "can", "could", "you",
    ];
    let words: Vec<&str> = text.split_whitespace().filter(|w| !idle.contains(w)).collect();
    let said = words.join(" ");
    let asks = [
        "aktifkan", "aktifin", "aktif", "nyalakan", "nyalain", "hidupkan", "masuk", "pakai", "pake", "ganti", "enable", "activate",
        "switch", "turn", "on",
    ];
    let only = |w: &&str| asks.contains(w) || matches!(*w, "bypass" | "mode" | "the" | "to" | "ke");
    let named = words.contains(&"bypass") && (words.contains(&"mode") || has(&words, &asks));
    if named && words.iter().all(only) {
        return Some(true);
    }
    let back = ["mode awal", "mode normal", "mode biasa", "mode sebelumnya", "normal mode", "previous mode"];
    let stop = ["matikan", "matiin", "nonaktifkan", "keluar", "stop", "off", "disable", "deactivate", "exit"];
    let asked = ["balik", "kembali", "ganti", "aktifkan", "pakai", "switch", "go", "back", "mode", "normal"];
    let returns = back.iter().any(|b| said.contains(b)) && has(&words, &asked) && words.len() <= 7;
    let stops = words.contains(&"bypass") && has(&words, &stop);
    (returns || stops).then_some(false)
}

#[cfg(test)]
mod tests {
    use super::{super::parse, *};

    #[test]
    fn power_itself_is_asked() {
        for (said, to) in [
            ("berubah ke bahasa Inggris, Power.", "en"),
            ("Ganti kebahasa Inggris.", "en"),
            ("coba ganti setting ke bahasa Inggris", "en"),
            ("Ganti bahasanya ke Indonesia", "id"),
            ("Switch to Indonesian please", "id"),
            ("Change your language to English", "en"),
        ] {
            assert_eq!(parse(said), Some(("language", json!({"to": to}))), "{said}");
        }
        for said in ["Ubah teks ini ke bahasa Inggris", "Apa bahasa Inggris dari kucing", "bahasa Inggris"] {
            assert!(parse(said).is_none(), "{said}");
        }
        for (said, change) in [("Perkecil kamu, Power.", "smaller"), ("Berkecil kamu, Power.", "smaller"), ("perbesar kamu", "bigger")] {
            assert_eq!(parse(said), Some(("appearance", json!({"change": change}))), "{said}");
        }
        for said in [
            "Buka QR dong",
            "Buka penyambungan ke HP Power.",
            "Tolong hubungkan HP saya",
            "Tampilkan kode QR",
            "pair my phone",
            "Kalau scan QR ke HP-nya,",
        ] {
            assert_eq!(parse(said).unwrap().0, "pair_phone", "{said}");
        }
        for said in [
            "hubungkan HP saya ke speaker bluetooth",
            "buka QR WhatsApp web",
            "bikin QR untuk toko saya",
            "HP saya rusak",
            "apa itu pairing HP",
        ] {
            assert!(parse(said).is_none_or(|p| p.0 != "pair_phone"), "{said}");
        }
        assert_eq!(parse("Change color to blue.").unwrap().1["change"], "blue");
        assert_eq!(parse("Make the orb smaller").unwrap().1["change"], "smaller");
        assert_eq!(parse("Ganti warna jadi merah").unwrap().1["change"], "red");
        assert!(parse("make yourself useful").is_none());
    }

    #[test]
    fn bypass_is_switched_only_on_purpose() {
        for on in [
            "Aktifkan mode bypass.",
            "Enable the Bay Bus Mode.",
            "Enable Vipass mode.",
            "Peter, tolong aktifkan mode by pass",
            "Enable bypass mode",
            "Turn on the bypass mode, Peter.",
            "Peter, bisa nyalakan mode bypass sekarang?",
            "Can you turn on bypass mode?",
        ] {
            assert_eq!(bypass_wanted(on), Some(true), "{on}");
        }
        for off in ["Matikan mode bypass", "Turn off bypass mode", "Balik lagi ke mode awal", "Kembali ke mode sebelumnya", "Normal mode"] {
            assert_eq!(bypass_wanted(off), Some(false), "{off}");
        }
        for neither in [
            "Apa itu mode bypass?",
            "Jangan aktifkan mode bypass",
            "Cari cara bypass mode di YouTube",
            "Buka mode gelap",
            "Don't turn on bypass mode",
            "Is bypass mode on?",
            "Bypass.",
        ] {
            assert_eq!(bypass_wanted(neither), None, "{neither}");
        }
    }

    #[test]
    fn the_follow_up_window_is_set_by_voice() {
        for (said, seconds) in [
            ("Peter, set the follow-up to 45 seconds.", 45),
            ("Set follow up duration to one minute", 60),
            ("Ubah durasi follow up jadi 20 detik dong", 20),
            ("Jeda dengarnya tiga puluh lima detik", 35),
            ("Follow up 2 menit", 120),
            ("Turn off follow up", 0),
            ("Matikan follow up", 0),
        ] {
            assert_eq!(follow_up_wanted(said), Some(seconds), "{said}");
            assert!(parse(said).is_none(), "{said} is taken by another command");
        }
        for neither in [
            "Remind me to follow up in 30 minutes",
            "Ingatkan saya follow up klien 10 menit lagi",
            "Timer 30 detik",
            "Apa itu follow up?",
            "Follow up",
        ] {
            assert_eq!(follow_up_wanted(neither), None, "{neither}");
        }
    }
}
