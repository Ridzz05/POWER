//! Simple commands run at once, without asking the model. Only a whole sentence matches,
//! and only when it asks for one thing.

use serde_json::{json, Value};

use crate::{lang, tools, widget::tint_named};

/// "change color to blue", "ganti warnanya ke biru dong", "perkecil orbnya": what the orb should become, or "" for a
/// colour that was not understood. Every word has to be one of these, but for a colour heard slightly wrong.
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
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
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

/// "Tutup semua aplikasi kecuali Chrome dan Word", "close everything except Spotify": what stays open, "" for the window in
/// front. `original` still has the commas between the names.
fn all_but_wanted(text: &str, original: &str) -> Option<Vec<String>> {
    let sep = [" kecuali ", " selain ", " except for ", " except ", " but "].into_iter().find(|sep| text.contains(sep))?;
    let (order, _) = text.split_once(sep)?;
    let what = ["tutup ", "close ", "quit "].iter().find_map(|verb| order.strip_prefix(verb))?;
    let words: Vec<&str> = what.split_whitespace().collect();
    let all = ["semua", "semuanya", "all", "everything"];
    let about = [
        "aplikasi", "aplikasinya", "program", "programnya", "jendela", "jendelanya", "app", "apps", "programs", "windows", "the", "my",
        "open", "yang", "terbuka", "saya",
    ];
    if !words.iter().any(|w| all.contains(w)) || !words.iter().all(|w| all.contains(w) || about.contains(w)) {
        return None;
    }
    let lower = original.to_lowercase();
    let names = lower.split_once(sep)?.1.replace(" dan ", ",").replace(" and ", ",").replace(" & ", ",");
    let mut keep = Vec::new();
    for name in names.split(',') {
        let idle =
            ["the", "my", "aplikasi", "jendela", "dan", "and", "dong", "ya", "power", "peter", "please", "tuan", "saja", "aja", "app"];
        let words: Vec<&str> = name.split_whitespace().filter(|w| !idle.contains(w)).collect();
        match words.join(" ").as_str() {
            "" => {}
            "ini" | "yang ini" | "this" | "this one" | "this window" => keep.push(String::new()),
            // Tabs are the browser's own, and "yang di layar" is for the model to find.
            name if words.iter().any(|w| matches!(*w, "tab" | "tabs" | "yang" | "itu" | "that")) || name.is_empty() => return None,
            name => keep.push(name.into()),
        }
    }
    (!keep.is_empty()).then_some(keep)
}

/// "Close all the other tabs": every word must belong to that order, so "don't close them" is not one.
fn other_tabs_wanted(text: &str) -> bool {
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let (verb, tab, other) = (["close", "tutup"], ["tab", "tabs", "tabnya"], ["other", "another", "others", "lain", "lainnya"]);
    let rest = ["all", "semua", "semuanya", "of", "the", "yang", "saja", "aja", "dong", "in", "di", "google", "chrome"];
    // Without "all", "the other tab" may mean just one of them.
    has(&["all", "semua", "semuanya"])
        && has(&verb)
        && has(&tab)
        && has(&other)
        && words.iter().all(|w| [&verb[..], &tab, &other, &rest].iter().any(|l| l.contains(w)))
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
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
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

/// "Remove the first and third tab", "tutup tab kedua": their places from the left. Every word must belong.
fn tab_places(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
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
    (!places.is_empty()).then(|| places.join(","))
}

/// "Aktifkan mode bypass" and back. Every word of a request to turn it on must be one that asks for it, so that
/// talk about it ("jangan aktifkan mode bypass", "apa itu mode bypass") changes nothing; turning it off is freer.
pub fn bypass_wanted(request: &str) -> Option<bool> {
    let mut text = request.to_lowercase().replace(['.', '!', '?', ',', '-'], " ");
    for heard in ["by pass", "bye pass", "buy pass", "bay pass", "bay bus", "by bass", "baypass", "baipas", "vipass", "bipass", "bypas "] {
        text = text.replace(heard, if heard.ends_with(' ') { "bypass " } else { "bypass" });
    }
    let words: Vec<&str> = text
        .split_whitespace()
        .filter(|w| {
            !matches!(
                *w,
                "power"
                    | "peter"
                    | "bung"
                    | "tuan"
                    | "sir"
                    | "hey"
                    | "halo"
                    | "oke"
                    | "ok"
                    | "okay"
                    | "please"
                    | "tolong"
                    | "coba"
                    | "mohon"
                    | "dong"
                    | "ya"
                    | "deh"
                    | "aja"
                    | "saja"
                    | "lah"
                    | "sekarang"
                    | "now"
                    | "bisa"
                    | "bisakah"
                    | "kamu"
                    | "can"
                    | "could"
                    | "you"
            )
        })
        .collect();
    let said = words.join(" ");
    let asks = [
        "aktifkan", "aktifin", "aktif", "nyalakan", "nyalain", "hidupkan", "masuk", "pakai", "pake", "ganti", "enable", "activate",
        "switch", "turn", "on",
    ];
    let only = |w: &&str| asks.contains(w) || matches!(*w, "bypass" | "mode" | "the" | "to" | "ke");
    let named = words.contains(&"bypass") && (words.contains(&"mode") || words.iter().any(|w| asks.contains(w)));
    if named && words.iter().all(only) {
        return Some(true);
    }
    let back = ["mode awal", "mode normal", "mode biasa", "mode sebelumnya", "normal mode", "previous mode"];
    let stop = ["matikan", "matiin", "nonaktifkan", "keluar", "stop", "off", "disable", "deactivate", "exit"];
    let asked = ["balik", "kembali", "ganti", "aktifkan", "pakai", "switch", "go", "back", "mode", "normal"];
    let returns = back.iter().any(|b| said.contains(b)) && words.iter().any(|w| asked.contains(w)) && words.len() <= 7;
    let stops = words.contains(&"bypass") && words.iter().any(|w| stop.contains(w));
    (returns || stops).then_some(false)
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

/// "Buka QR", "hubungkan HP saya", "pair my phone": the code the phone scans.
fn pairing_wanted(text: &str) -> bool {
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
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
    words.len() <= 10 && !other && (has(&["qr", "barcode"]) && (show || join || phone) || join && phone || show && has(&["pairing"]))
}

/// "Ganti ke bahasa Inggris", "switch your settings to Indonesian": the language of what Power writes. Every word has to
/// be one of these: "ubah teks ini ke bahasa Inggris" is a translation.
fn language_wanted(text: &str) -> Option<&'static str> {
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
        ["english" | "inggris"] if has_verb => Some("en"),
        ["indonesian" | "indonesia"] if has_verb => Some("id"),
        _ => None,
    }
}

/// "PDF Reader", "Document Scanner": more than the kind of a file, and installed.
fn names_app(name: &str) -> bool {
    name.split(' ').filter(|w| !matches!(*w, "saya" | "my" | "the")).count() > 1 && tools::is_app(name)
}

/// "Buka folder skripsi di drive D", "open my downloads folder", "buka drive C", "buka PDF skripsi bab 2": where to look
/// and for what.
fn folder_wanted(text: &str) -> Option<(&'static str, Value)> {
    let verbs = ["buka ", "bukain ", "open ", "tampilkan ", "tunjukkan ", "show me ", "show ", "masuk ke ", "go to "];
    let mut words: Vec<&str> = verbs.iter().find_map(|verb| text.strip_prefix(verb))?.split_whitespace().collect();
    let is_folder = |w: &&str| matches!(*w, "folder" | "folders" | "foldernya" | "direktori" | "directory");
    let is_place = |w: &str| matches!(w, "di" | "in" | "on" | "dari" | "from" | "ke");
    // The kind comes first, and "file foto" may narrow it; "foto" alone may be one on the web.
    let kinds = [
        "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "word", "excel", "powerpoint", "foto", "gambar", "photo", "picture", "image",
        "video",
    ];
    words.drain(..words.iter().take_while(|w| matches!(**w, "the" | "my")).count());
    let mut kind = match words.first() {
        Some(&("file" | "filenya" | "berkas" | "dokumen" | "document")) => "file",
        Some(&first) if kinds[..7].contains(&first) => first,
        _ => "",
    };
    if !kind.is_empty() {
        // An installed app goes before a file of that name.
        if names_app(&words.join(" ")) {
            return None;
        }
        words.remove(0);
        if let Some(at) = words.first().and_then(|w| kinds.iter().position(|k| k == w)).filter(|_| kind == "file") {
            kind = kinds[at];
            words.remove(0);
        }
    }
    let mut drive = String::new();
    // As the letters are heard: "drive D", "drive de", "di D".
    if let Some(mut at) = words.iter().position(|w| matches!(*w, "drive" | "disk" | "disc" | "partisi" | "hardisk" | "harddisk")) {
        let letter = words.get(at + 1).map(|w| w.trim_end_matches(':'))?;
        drive = match letter {
            "ce" | "si" | "see" | "sea" => "c",
            "de" | "di" | "dee" | "the" => "d",
            one if one.len() == 1 && one.chars().all(|c| c.is_ascii_lowercase()) => one,
            _ => return None,
        }
        .into();
        words.drain(at..at + 2);
        while at > 0 && (is_place(words[at - 1]) || matches!(words[at - 1], "local" | "lokal" | "the")) {
            at -= 1;
            words.remove(at);
        }
    } else if kind.is_empty() && !words.iter().any(is_folder) {
        return None;
    } else if let [.., place, letter] = words[..] {
        let letter = letter.trim_end_matches(':');
        if is_place(place) && letter.len() == 1 && letter.chars().all(|c| c.is_ascii_lowercase()) {
            drive = letter.into();
            words.truncate(words.len() - 2);
        }
    }
    // "Folder ini", "folder yang di layar": to be looked at, and that is the model's.
    if words.iter().any(|w| matches!(*w, "ini" | "itu" | "tadi" | "layar" | "this" | "that" | "screen" | "baru" | "new")) {
        return None;
    }
    words.retain(|w| !is_folder(w) && !matches!(*w, "yang" | "bernama" | "namanya" | "named" | "called" | "the" | "dalam" | "inside"));
    // Which app to open it with, or which is the newest, is for the model.
    if !kind.is_empty()
        && words
            .iter()
            .any(|w| matches!(*w, "dengan" | "pakai" | "with" | "using" | "terbaru" | "terakhir" | "latest" | "last" | "manager"))
    {
        return None;
    }
    // Where it is said to be, unless that is only this PC.
    let mut inside = "";
    let text = words.join(" ");
    let mut name = text.trim();
    if let Some((at, long)) = [" di ", " in ", " dari ", " from "].iter().filter_map(|place| Some((name.rfind(place)?, place.len()))).max()
    {
        (name, inside) = (&name[..at], name[at + long..].trim());
        if matches!(
            inside,
            "laptop"
                | "laptop saya"
                | "komputer"
                | "komputer saya"
                | "pc"
                | "pc saya"
                | "explorer"
                | "file explorer"
                | "my computer"
                | "my pc"
                | "my laptop"
        ) {
            inside = "";
        }
    }
    let name = name.trim_start_matches("my ").trim_end_matches(" saya").trim();
    let name = if matches!(name, "saya" | "my" | "di" | "in") { "" } else { name };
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

/// "The second monitor", "layar sebelah": which one.
fn monitor_named(place: &str) -> Option<&'static str> {
    let screen = ["monitor", "layar", "screen", "display"];
    let (screens, which): (Vec<&str>, Vec<&str>) =
        place.split_whitespace().filter(|word| !["the", "my"].contains(word)).partition(|word| screen.contains(word));
    match (screens.len(), which.as_slice()) {
        (1, ["1" | "satu" | "pertama" | "utama" | "one" | "first" | "main" | "primary"]) => Some("first_monitor"),
        (1, ["2" | "dua" | "kedua" | "two" | "second"]) => Some("second_monitor"),
        (1, ["lain" | "sebelah" | "satunya" | "berikutnya" | "other" | "next"]) => Some("other_monitor"),
        _ => None,
    }
}

/// "Minimize Spotify", "geser Chrome ke kiri", "move it to the other monitor": what to do with the window of which app, ""
/// for the one in front.
fn window_named(text: &str) -> Option<(&'static str, &str)> {
    let whole = [
        ("minimize", &["minimize ", "minimise ", "minimalkan ", "kecilkan jendela "][..]),
        ("maximize", &["maximize ", "maximise ", "maksimalkan ", "besarkan jendela "]),
    ];
    let found = whole.iter().find_map(|(how, verbs)| Some((*how, verbs.iter().find_map(|verb| text.strip_prefix(verb))?)));
    let sides = [
        ("left", [" ke kiri", " di kiri", " to the left", " on the left", " left"]),
        ("right", [" ke kanan", " di kanan", " to the right", " on the right", " right"]),
    ];
    let (how, name) = found.or_else(|| {
        let moved = ["geser ", "pindahkan ", "taruh ", "snap ", "put ", "move "].iter().find_map(|verb| text.strip_prefix(verb))?;
        let monitor = [" ke ", " di ", " to ", " on "].iter().find_map(|to| {
            let (name, place) = moved.rsplit_once(to)?;
            Some((monitor_named(place)?, name))
        });
        monitor.or_else(|| sides.iter().find_map(|(how, ends)| Some((*how, ends.iter().find_map(|end| moved.strip_suffix(end))?))))
    })?;
    let name = ["the ", "jendela ", "aplikasi "].iter().fold(name, |name, lead| name.strip_prefix(lead).unwrap_or(name));
    let name = name.strip_suffix(" window").unwrap_or(name);
    if how.ends_with("monitor") && ["jendela", "jendelanya", "ini", "window", "this", "it"].contains(&name) {
        return Some((how, ""));
    }
    (!name.is_empty()).then_some((how, name))
}

/// "Scroll down three times", "mundur 2 kali": the command, and how often.
fn repeated(text: &str) -> Option<(&str, u64)> {
    if let Some(command) = text.strip_suffix(" twice") {
        return Some((command, 2));
    }
    let (command, times) = text.strip_suffix(" times").or_else(|| text.strip_suffix(" kali"))?.rsplit_once(' ')?;
    let times = tools::answers::number(times, true).filter(|n| n.fract() == 0.0 && (1.0..=10.0).contains(n))?;
    Some((command, times as u64))
}

/// What whisper makes of "tutup setting" and "tutup tab" from across a room.
fn misheard(text: &str) -> String {
    let text = text.replace("kebawah", "ke bawah").replace("upsetting", "tutup setting");
    let mut words: Vec<&str> = text.split_whitespace().collect();
    if let [verb, what, rest @ ..] = &mut words[..] {
        if *verb == "tetap" && ["setting", "settings", "setelan", "pengaturan", "tab", "browser"].contains(what) {
            *verb = "tutup";
        }
        let alone = rest.first().is_none_or(|next| *next == "browser");
        if *verb == "tutup" && alone && ["tap", "ta", "tak", "that", "tabs"].contains(what) {
            *what = "tab";
        }
    }
    words.join(" ")
}

/// "Tutup tab browser Smile", "close the Smile tab": the words of the title. "The other tab" is not one.
fn tab_wanted(text: &str) -> Option<String> {
    let what = ["tutup ", "close the ", "close "].iter().find_map(|verb| text.strip_prefix(verb))?;
    let mut words: Vec<&str> = what.split_whitespace().collect();
    if !matches!(words.first(), Some(&("tab" | "tabnya"))) && words.last() != Some(&"tab") {
        return None;
    }
    let vague = [
        "lain", "lainnya", "semua", "sebelah", "sebelahnya", "pertama", "kedua", "terakhir", "ini", "itu", "tadi", "other", "others",
        "all", "first", "second", "last", "this", "that", "next", "previous",
    ];
    words.retain(|w| !matches!(*w, "tab" | "tabnya" | "browser" | "browsernya" | "yang" | "judulnya" | "di" | "in" | "called" | "named"));
    (!words.is_empty() && !words.iter().any(|w| vague.contains(w))).then(|| words.join(" "))
}

/// "Buka Word", "open Steam": an app that is certainly installed, or the browser. The model at times makes a website or
/// another app of it.
fn app_wanted(text: &str) -> Option<(&'static str, Value)> {
    let closed = ["tutup ", "close ", "exit ", "quit ", "keluar dari "].iter().find_map(|verb| text.strip_prefix(verb));
    if closed.is_some_and(tools::is_browser) {
        return Some(("close_app", json!({"app": "browser"})));
    }
    if let Some(app) = closed.filter(|app| tools::is_open(app) || tools::is_app(app)) {
        return Some(("close_app", json!({"app": app})));
    }
    let shown = ["pindah ke ", "beralih ke ", "kembali ke ", "tampilkan ", "switch to ", "go back to ", "go to ", "show me ", "show "];
    if let Some(app) = shown.iter().find_map(|verb| text.strip_prefix(verb)) {
        let app = app.trim_start_matches("jendela ").trim_start_matches("aplikasi ").trim_end_matches(" window");
        if tools::is_open(app) || tools::is_browser(app) {
            return Some(("switch_to", json!({"app": app})));
        }
    }
    let name = ["buka ", "open ", "launch "].iter().find_map(|verb| text.strip_prefix(verb))?;
    // "Buka folder" or "buka file", with no name, is not an app that happens to start with that word.
    let folder = name.split(' ').any(|w| matches!(w, "folder" | "folders" | "foldernya" | "direktori" | "directory"))
        || ["file", "berkas", "dokumen", "document", "pdf"].contains(&name.split(' ').next()?)
            && !name.starts_with("file explorer")
            && !names_app(name);
    (tools::is_browser(name) || !folder && name.split(' ').count() <= 5 && tools::is_app(name)).then(|| ("open", json!({"target": name})))
}

pub fn parse(request: &str) -> Option<(&'static str, Value)> {
    let original = request.trim().trim_end_matches(['.', '!', '?', ',']);
    let mut text = original.to_lowercase().replace(',', "");
    // Again until nothing comes off: "could you please ..." has two.
    while let Some(rest) = [
        "please ", "can you ", "could you ", "no ", "okay ", "ok ", "just ", "now ", "tolong ", "coba ", "bisa ", "bisakah ", "kamu ",
        "oke ", "sekarang ", "mohon ", "silakan ", "saya mau ", "aku mau ", "saya ingin ", "ayo ", "eh ", "power ",
    ]
    .iter()
    .find_map(|lead| text.strip_prefix(lead))
    {
        text = rest.to_string();
    }
    while let Some(rest) = [
        " please", " for me", " again", " a bit", " a little", " more", " now", " dong", " ya", " sekarang", " lagi", " sedikit", " saja",
        " power", " peter", " deh", " nih", " aja", " dikit", " tuan", " untuk saya", " buat saya",
    ]
    .iter()
    .find_map(|tail| text.strip_suffix(tail))
    {
        text = rest.to_string();
    }
    for (verb, spoken) in [
        ("buka ", &["bukakan saya ", "bukakan ", "bukain ", "buka "][..]),
        ("tutup ", &["tutupkan ", "tutupin ", "tutup "]),
        ("scroll ", &["skrol ", "scroll "]),
        ("klik ", &["klikkan ", "klik pada ", "klik di ", "tekan tombol ", "pencet tombol ", "klik "]),
        ("tekan ", &["pencet ", "tekan "]),
        ("ketik ", &["ketikkan ", "ketikin ", "ketik "]),
    ] {
        if let Some(what) = spoken.iter().find_map(|lead| text.strip_prefix(lead)) {
            let kinds = ["website ", "situs ", "aplikasi "];
            let what =
                if verb == "buka " || verb == "tutup " { kinds.iter().find_map(|k| what.strip_prefix(k)).unwrap_or(what) } else { what };
            text = format!("{verb}{what}");
            break;
        }
    }
    text = misheard(&text);
    if let Some((command, times)) = repeated(&text) {
        if let Some((name, mut args)) = parse(command) {
            if name == "scroll" || args["key"].as_str().is_some_and(|key| tools::REPEATABLE.contains(&key)) {
                args["times"] = json!(times);
                return Some((name, args));
            }
        }
    }
    let scroll = |d: &str| Some(("scroll", json!({"direction": d})));
    let key = |k: &str| Some(("press_key", json!({"key": k})));
    let media = |a: &str| Some(("media", json!({"action": a})));
    let open = |t: &str| Some(("open", json!({"target": t})));
    let look = |c: &str| Some(("appearance", json!({"change": c})));
    if let Some(to) = look_wanted(&text) {
        return look(to);
    }
    let volume = ["volume", "volumenya", "suara", "suaranya"];
    if let Some(percent) = level_wanted(&text, &volume) {
        return Some(("volume", json!({"percent": percent})));
    }
    if let Some(step) = step_wanted(&text, &volume) {
        return Some(("volume_by", json!({"step": step})));
    }
    let brightness = ["kecerahan", "kecerahannya", "kecerahan layar", "brightness", "layar", "layarnya", "screen", "terang"];
    if ["cerah", "bright", "terang"].iter().any(|w| text.contains(w)) {
        if let Some(percent) = level_wanted(&text, &brightness) {
            return Some(("brightness", json!({"percent": percent})));
        }
        if let Some(step) = step_wanted(&text, &brightness) {
            return Some(("brightness", json!({"step": step})));
        }
    }
    // The owner is asked for a yes before any command.
    let run = |command: &str, purpose: &str| Some(("run_command", json!({"command": command, "purpose": purpose})));
    let arrange = |how: &str| Some(("arrange", json!({"how": how})));
    match text.as_str() {
        "minimize"
        | "minimize it"
        | "minimize the window"
        | "minimize this window"
        | "minimalkan"
        | "minimalkan jendela"
        | "minimalkan jendelanya"
        | "minimalkan jendela ini"
        | "kecilkan jendela"
        | "kecilkan jendelanya"
        | "sembunyikan jendela ini" => return arrange("minimize"),
        "maximize"
        | "maximize it"
        | "maximize the window"
        | "maximize this window"
        | "maksimalkan"
        | "maksimalkan jendela"
        | "maksimalkan jendelanya"
        | "maksimalkan jendela ini"
        | "besarkan jendela"
        | "besarkan jendelanya" => return arrange("maximize"),
        "snap left"
        | "snap the window left"
        | "snap the window to the left"
        | "put the window on the left"
        | "geser jendela ke kiri"
        | "taruh jendela di kiri"
        | "jendela ke kiri"
        | "pindahkan jendela ke kiri" => return arrange("left"),
        "snap right"
        | "snap the window right"
        | "snap the window to the right"
        | "put the window on the right"
        | "geser jendela ke kanan"
        | "taruh jendela di kanan"
        | "jendela ke kanan"
        | "pindahkan jendela ke kanan" => return arrange("right"),
        "take a screenshot"
        | "screenshot"
        | "take a picture of the screen"
        | "ambil screenshot"
        | "ambil tangkapan layar"
        | "tangkap layar"
        | "tangkapan layar"
        | "screenshot layar"
        | "foto layar" => return Some(("screenshot", json!({}))),
        "tidurkan laptop"
        | "tidurkan laptopnya"
        | "tidurkan laptop saya"
        | "tidurkan pc"
        | "tidurkan komputer"
        | "tidurkan komputernya"
        | "put the pc to sleep"
        | "put my pc to sleep"
        | "put the computer to sleep"
        | "put my computer to sleep"
        | "put the laptop to sleep"
        | "put my laptop to sleep" => {
            return Some((
                "run_command",
                json!({
                    "command": "Add-Type -AssemblyName System.Windows.Forms; \
                                [System.Windows.Forms.Application]::SetSuspendState('Suspend', $false, $false)",
                    "purpose": lang::pick("put this PC to sleep", "menidurkan PC ini"),
                }),
            ))
        }
        // Without /f, and at once: with a delay Windows would force apps to close and lose unsaved work.
        "matikan laptop"
        | "matikan laptopnya"
        | "matikan laptop saya"
        | "matikan pc"
        | "matikan komputer"
        | "matikan komputernya"
        | "shut down the pc"
        | "shut down my pc"
        | "shut down the computer"
        | "shut down my computer"
        | "shut down the laptop"
        | "shut down my laptop"
        | "turn off the pc"
        | "turn off my pc"
        | "turn off the computer"
        | "turn off my computer"
        | "turn off the laptop"
        | "turn off my laptop" => return run("shutdown /s /t 0", lang::pick("shut this PC down", "mematikan PC ini")),
        "restart laptop"
        | "restart laptopnya"
        | "restart laptop saya"
        | "restart pc"
        | "restart komputer"
        | "nyalakan ulang laptop"
        | "nyalakan ulang pc"
        | "nyalakan ulang komputer"
        | "restart the pc"
        | "restart my pc"
        | "restart the computer"
        | "restart my computer"
        | "restart the laptop"
        | "restart my laptop"
        | "reboot"
        | "reboot the pc"
        | "reboot my pc" => return run("shutdown /r /t 0", lang::pick("restart this PC", "menyalakan ulang PC ini")),
        "lock the pc" | "lock my pc" | "lock the computer" | "lock the laptop" | "lock my laptop" | "lock the screen"
        | "lock my computer" | "kunci laptop" | "kunci laptopnya" | "kunci laptop saya" | "kunci pc" | "kunci komputer" | "kunci layar"
        | "kunci layarnya" => return Some(("lock", json!({}))),
        "restore the window" | "kembalikan ukuran jendela" | "kembalikan ukuran jendelanya" => return arrange("restore"),
        "show the desktop"
        | "show desktop"
        | "tampilkan desktop"
        | "ke desktop"
        | "minimize all"
        | "minimize everything"
        | "minimalkan semua"
        | "minimalkan semua jendela" => return arrange("desktop"),
        "terangkan layar"
        | "terangkan layarnya"
        | "cerahkan layar"
        | "cerahkan layarnya"
        | "naikkan kecerahan"
        | "naikkan kecerahannya"
        | "tambah kecerahan"
        | "naikkan kecerahan layar"
        | "brightness up"
        | "make the screen brighter"
        | "increase the brightness"
        | "turn up the brightness" => return Some(("brightness", json!({"step": 20}))),
        "redupkan layar"
        | "redupkan layarnya"
        | "gelapkan layar"
        | "gelapkan layarnya"
        | "turunkan kecerahan"
        | "turunkan kecerahannya"
        | "kurangi kecerahan"
        | "turunkan kecerahan layar"
        | "brightness down"
        | "make the screen darker"
        | "dim the screen"
        | "decrease the brightness"
        | "turn down the brightness" => return Some(("brightness", json!({"step": -20}))),
        _ => {}
    }
    if let Some(action) = volume_wanted(&text) {
        return media(action);
    }
    if let Some((app, mut change)) = app_volume_wanted(&text).filter(|(app, _)| tools::is_running(app)) {
        change["app"] = json!(app);
        return Some(("app_volume", change));
    }
    if let Some(keep) = all_but_wanted(&text, original) {
        return Some(("close_all_but", json!({"keep": keep})));
    }
    if let Some(to) = language_wanted(&text) {
        return Some(("language", json!({"to": to})));
    }
    if pairing_wanted(&text) {
        return Some(("pair_phone", json!({})));
    }
    match text.as_str() {
        "open settings"
        | "open your settings"
        | "open power settings"
        | "buka pengaturan"
        | "buka pengaturanmu"
        | "buka pengaturannya"
        | "buka pengaturan power"
        | "buka setelan"
        | "buka setelanmu"
        | "buka setting"
        | "buka settings" => Some(("open_settings", json!({}))),
        "scroll down"
        | "scroll it down"
        | "scroll the page down"
        | "page down"
        | "gulir ke bawah"
        | "scroll ke bawah"
        | "geser ke bawah"
        | "gulir turun"
        | "gulir bawah"
        | "geser turun"
        | "scroll bawah"
        | "scroll turun"
        | "ke bawah"
        | "turun ke bawah" => scroll("down"),
        "scroll up" | "scroll it up" | "scroll the page up" | "page up" | "gulir ke atas" | "scroll ke atas" | "geser ke atas"
        | "gulir naik" | "gulir atas" | "geser naik" | "scroll atas" | "scroll naik" | "ke atas" | "naik ke atas" => scroll("up"),
        "scroll to the top" | "go to the top" | "gulir ke paling atas" | "scroll ke paling atas" | "ke paling atas" => scroll("top"),
        "scroll to the bottom" | "go to the bottom" | "gulir ke paling bawah" | "scroll ke paling bawah" | "ke paling bawah" => {
            scroll("bottom")
        }
        "close chrome"
        | "close google chrome"
        | "exit chrome"
        | "exit google chrome"
        | "quit chrome"
        | "quit google chrome"
        | "close the chrome"
        | "tutup chrome"
        | "tutup google chrome"
        | "keluar dari chrome"
        | "keluar dari google chrome" => Some(("close_app", json!({"app": "chrome"}))),
        "close calculator" | "close the calculator" | "tutup kalkulator" => Some(("close_app", json!({"app": "calculator"}))),
        "close notepad" | "close the notepad" | "tutup notepad" => Some(("close_app", json!({"app": "notepad"}))),
        "go back" | "kembali" | "balik" | "mundur" | "halaman sebelumnya" | "kembali ke halaman sebelumnya" => key("back"),
        "close the tab" | "close tab" | "close this tab" | "tutup tab" | "tutup tab ini" | "tutup tab itu" | "tutup tabnya" => {
            key("close_tab")
        }
        "new tab" | "open a new tab" | "tab baru" | "buka tab baru" => key("new_tab"),
        "next tab" | "tab berikutnya" | "tab selanjutnya" | "pindah tab" | "ganti tab" => key("next_tab"),
        "previous tab" | "tab sebelumnya" => key("previous_tab"),
        "reopen the tab"
        | "reopen the closed tab"
        | "reopen the last tab"
        | "bring back the tab"
        | "buka lagi tab tadi"
        | "buka lagi tab yang tadi"
        | "buka lagi tab yang ditutup"
        | "buka lagi tab yang tadi ditutup"
        | "buka kembali tab yang ditutup"
        | "buka kembali tab yang tadi ditutup"
        | "kembalikan tab tadi"
        | "kembalikan tab yang tadi ditutup" => key("reopen_tab"),
        "zoom in" | "zoom in the page" | "perbesar tampilan" | "perbesar tampilannya" | "perbesar halaman" | "perbesar halamannya" => {
            key("zoom_in")
        }
        "zoom out" | "zoom out the page" | "perkecil tampilan" | "perkecil tampilannya" | "perkecil halaman" | "perkecil halamannya" => {
            key("zoom_out")
        }
        "reset zoom" | "reset the zoom" | "zoom normal" | "kembalikan zoom" | "kembalikan ukuran halaman" => key("zoom_reset"),
        "refresh"
        | "refresh the page"
        | "muat ulang"
        | "muat ulang halaman"
        | "muat ulang halamannya"
        | "refresh halaman"
        | "refresh halamannya"
        | "muat ulang halaman ini"
        | "segarkan halaman" => key("refresh"),
        "press enter" | "tekan enter" => key("enter"),
        "press escape" | "tekan escape" => key("escape"),
        "press space" | "tekan spasi" => key("space"),
        "full screen" | "fullscreen" | "layar penuh" | "buat layar penuh" | "jadikan layar penuh" | "buat jadi layar penuh" => {
            key("fullscreen")
        }
        "pause" | "play" | "pause the video" | "play the video" | "pause the music" | "jeda" | "jeda videonya" | "jeda musiknya"
        | "jeda lagunya" | "jeda dulu" | "pause videonya" | "pause musiknya" | "pause lagunya" | "hentikan videonya"
        | "hentikan musiknya" | "hentikan lagunya" | "putar videonya" | "putar musiknya" | "putar lagunya" | "lanjutkan videonya"
        | "lanjutkan musiknya" | "lanjutkan lagunya" | "play the music" => media("play_pause"),
        "next song" | "next track" | "lagu berikutnya" | "lagu selanjutnya" => media("next"),
        "previous song" | "previous track" | "lagu sebelumnya" => media("previous"),
        "volume up" | "turn it up" | "turn up the volume" => media("volume_up"),
        "volume down" | "turn it down" | "turn down the volume" => media("volume_down"),
        "mute" | "bisukan" => media("mute"),
        "unmute" => media("unmute"),
        "open chrome" | "open google chrome" | "buka chrome" | "buka google chrome" => open("chrome"),
        "open notepad" | "buka notepad" => open("notepad"),
        "open calculator" | "open the calculator" | "buka kalkulator" => open("calc"),
        "open file explorer" | "open explorer" | "buka file explorer" | "buka explorer" => open("explorer"),
        "open youtube" | "buka youtube" => open("https://www.youtube.com"),
        "open google" | "buka google" => open("https://www.google.com"),
        "open gmail" | "buka gmail" => open("https://mail.google.com"),
        _ if tab_places(&text).is_some() => Some(("close_tabs", json!({"which": tab_places(&text)?}))),
        // "search for cats and open the first one" is two requests: the model takes those.
        _ if [" and ", " then ", " dan ", " lalu ", " terus ", " kemudian "]
            .iter()
            .any(|w| text.trim_start_matches("open youtube and ").trim_start_matches("buka youtube dan ").contains(w)) =>
        {
            None
        }
        "close settings"
        | "close your settings"
        | "close the settings"
        | "close power settings"
        | "close setting"
        | "tutup setting"
        | "tutup settings"
        | "tutup settingnya"
        | "tutup setelan"
        | "tutup setelannya"
        | "tutup setelanmu"
        | "tutup pengaturan"
        | "tutup pengaturannya"
        | "tutup pengaturanmu"
        | "tutup halaman pengaturan"
        | "tutup halaman setelan" => Some(("close_settings", json!({}))),
        _ => {
            if other_tabs_wanted(&text) {
                return Some(("close_other_tabs", json!({})));
            }
            if let Some((how, app)) = window_named(&text).filter(|(_, app)| app.is_empty() || tools::is_open(app) || tools::is_browser(app))
            {
                return Some(("arrange", json!({"how": how, "app": app})));
            }
            if let Some(title) = tab_wanted(&text) {
                return Some(("close_tab", json!({"title": title})));
            }
            if let Some(found) = folder_wanted(&text) {
                return Some(found);
            }
            // The words after the command keep their original capitals.
            let rest = |prefix: &str| {
                let found = text.strip_prefix(prefix)?;
                let lower = original.to_lowercase();
                let at = lower.rfind(found)?;
                // To the end: "ya", "lagi" or "Power" at the end belong to what is typed, searched or clicked.
                Some(original.get(at..).unwrap_or(found).to_string())
            };
            if let Some(what) = song(&text, &rest) {
                return Some(("play", json!({"what": what})));
            }
            // "cari resep rendang di youtube", as it is more often put.
            for (place, results) in [
                (" on youtube", "https://www.youtube.com/results?search_query="),
                (" di youtube", "https://www.youtube.com/results?search_query="),
                (" di google", "https://www.google.com/search?q="),
                (" di internet", "https://www.google.com/search?q="),
            ] {
                let Some(short) = text.strip_suffix(place) else { continue };
                let lead = ["search for ", "carikan saya ", "carikan ", "cariin ", "cari "].iter().find(|lead| short.starts_with(**lead));
                if let Some(q) = lead.and_then(|lead| rest(lead)) {
                    let end = q.to_lowercase().rfind(place)?;
                    return open(&format!("{results}{}", crate::tools::encode(q.get(..end)?)));
                }
            }
            for prefix in [
                "search youtube for ", "open youtube and search for ", "open youtube and search ", "open youtube and type ",
                "cari di youtube ", "buka youtube dan cari ",
            ] {
                if let Some(q) = rest(prefix) {
                    let q = q.trim_matches(['"', '\'']);
                    return open(&format!("https://www.youtube.com/results?search_query={}", crate::tools::encode(q)));
                }
            }
            if let Some(q) =
                rest("search for ").or_else(|| rest("google ")).or_else(|| rest("cari di google ")).or_else(|| rest("cari di internet "))
            {
                return Some(("web_search", json!({"query": q})));
            }
            let twice = [
                "double click on ", "double click ", "double-click on ", "double-click ", "klik dua kali ", "klik 2 kali ", "klik ganda ",
                "double klik ", "dobel klik ",
            ];
            if let Some(t) = twice.iter().find_map(|lead| rest(lead)) {
                return Some(("double_click", json!({"target": t})));
            }
            // "klik ikon GIMP dua kali": the model sorts out the words around the name.
            if text.ends_with(" dua kali") || text.ends_with(" twice") {
                return None;
            }
            if let Some(t) = rest("click on ").or_else(|| rest("click ")).or_else(|| rest("klik ")) {
                return Some(("click", json!({"target": t})));
            }
            rest("type ").or_else(|| rest("ketik ")).map(|t| ("type_text", json!({"text": t}))).or_else(|| app_wanted(&text))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn simple_commands_skip_the_model() {
        assert_eq!(parse("No, just scroll down again.").unwrap().1["direction"], "down");
        assert_eq!(parse("Open your settings.").unwrap().0, "open_settings");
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
        for (said, name, args) in [
            ("tutup setting.", "close_settings", json!({})),
            ("Tutup setting power.", "close_settings", json!({})),
            ("Tutup browser saya, Power.", "close_app", json!({"app": "browser"})),
            ("close my browser", "close_app", json!({"app": "browser"})),
            ("Buka browser saya", "open", json!({"target": "browser saya"})),
            ("Bukakan saya File Explorer", "open", json!({"target": "file explorer"})),
        ] {
            assert_eq!(parse(said).map(|p| p.0), Some(name), "{said}");
            assert!(name == "open" || parse(said).unwrap().1 == args, "{said}");
        }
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
        for (said, title) in
            [("Tutup tab browser Smile.", "smile"), ("tutup tab yang mamacita", "mamacita"), ("Close the YouTube tab", "youtube")]
        {
            assert_eq!(parse(said), Some(("close_tab", json!({"title": title}))), "{said}");
        }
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
        for (said, how) in [
            ("Minimalkan jendela ini", "minimize"),
            ("Maximize the window.", "maximize"),
            ("Tampilkan desktop", "desktop"),
            ("Geser jendela ke kiri.", "left"),
        ] {
            assert_eq!(parse(said), Some(("arrange", json!({"how": how}))), "{said}");
        }
        assert_eq!(parse("Ambil screenshot dong."), Some(("screenshot", json!({}))));
        for said in ["Tolong tidurkan laptop saya", "Put my PC to sleep."] {
            assert_eq!(parse(said).map(|p| p.0), Some("run_command"), "{said}");
        }
        for (said, command) in [
            ("Tolong matikan laptop saya", "shutdown /s /t 0"),
            ("Shut down the computer.", "shutdown /s /t 0"),
            ("Restart the PC", "shutdown /r /t 0"),
        ] {
            assert_eq!(parse(said).unwrap().1["command"], command, "{said}");
        }
        for said in ["Jangan matikan laptop", "Matikan laptop jam 10", "Turn off the lights", "Restart the video"] {
            assert!(parse(said).is_none_or(|p| p.0 != "run_command"), "{said}");
        }
        assert_eq!(parse("Kunci laptopnya."), Some(("lock", json!({}))));
        assert_ne!(parse("Kunci jawaban matematika").map(|p| p.0), Some("lock"));
        for said in ["naikkan volume 10", "volume 500", "volume kubus 3 meter", "putar musik 50 volume"] {
            assert!(parse(said).is_none_or(|p| p.0 != "volume"), "{said}");
        }
        for said in ["Upsetting Power.", "Tetap setting power.", "Tutup, setting Power."] {
            assert_eq!(parse(said).map(|p| p.0), Some("close_settings"), "{said}");
        }
        for (said, tool) in [("Tutup, tap.", "press_key"), ("Tutup that browser smile.", "close_tab"), ("Scroll kebawah.", "scroll")] {
            assert_eq!(parse(said).map(|p| p.0), Some(tool), "{said}");
        }
        assert!(parse("Tetap di sini").is_none() && parse("tutup tak apa apa").is_none());
        for said in ["Tutup tab lainnya", "close all tabs", "tutup tab sebelah", "Close the other tab"] {
            assert!(parse(said).is_none(), "{said}");
        }
        for (said, change) in [("Perkecil kamu, Power.", "smaller"), ("Berkecil kamu, Power.", "smaller"), ("perbesar kamu", "bigger")] {
            assert_eq!(parse(said), Some(("appearance", json!({"change": change}))), "{said}");
        }
        assert_eq!(parse("Ganti musik ke Mamacita."), Some(("play", json!({"what": "Mamacita"}))));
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
        assert!(parse("open windows settings").is_none());
        assert_eq!(parse("Change color to blue.").unwrap().1["change"], "blue");
        assert_eq!(parse("Make the orb smaller").unwrap().1["change"], "smaller");
        assert_eq!(parse("Ganti warna jadi merah").unwrap().1["change"], "red");
        assert!(parse("make yourself useful").is_none());
        assert_eq!(parse("Open Google Chrome.").unwrap().1["target"], "chrome");
        assert_eq!(parse("Click on the Subscribe button.").unwrap().1["target"], "the Subscribe button");
        assert!(parse("Open YouTube and search for cats").unwrap().1["target"].as_str().unwrap().ends_with("=cats"));
        let youtube = parse("Could you please open YouTube and type \"SpongeBob\"?").unwrap();
        assert_eq!(youtube.1["target"], "https://www.youtube.com/results?search_query=SpongeBob");
        assert_eq!(parse("Tolong gulir ke bawah lagi, ya.").unwrap().1["direction"], "down");
        assert_eq!(parse("Klik tombol Subscribe").unwrap().1["target"], "tombol Subscribe");
        assert!(parse("Buka YouTube dan cari kucing lucu").unwrap().1["target"].as_str().unwrap().ends_with("=kucing%20lucu"));
        for text in ["Bukakan saya YouTube Power.", "Bukakan saya website YouTube.", "Buka situs YouTube"] {
            assert_eq!(parse(text).unwrap().1["target"], "https://www.youtube.com", "{text}");
        }
        assert_eq!(parse("Search for SpongeBob movies").unwrap().1["query"], "SpongeBob movies");
    }

    #[test]
    fn indonesian_is_understood_as_well_as_english() {
        for (said, tool, what) in [
            // The first two were said to it, and only answered.
            ("Ganti ke warna emas", "appearance", "gold"),
            ("Ganti ke warna ungu power", "appearance", "purple"),
            ("Ubah warnanya jadi hijau dong.", "appearance", "green"),
            ("Tolong ganti warna orb menjadi biru, ya.", "appearance", "blue"),
            ("Jadikan warnamu putih", "appearance", "white"),
            ("Biru.", "appearance", "blue"),
            // As whisper wrote them down.
            ("Ganti kewarna mas.", "appearance", "gold"),
            ("Tolong ganti warna orang menjadi hijau.", "appearance", "green"),
            ("ubah warna ke merak", "appearance", "red"),
            ("Change the color to cold", "appearance", "gold"),
            // No colour, or none that can be made out: Power asks which.
            ("berubah warna ke warna", "appearance", ""),
            ("Ubah warnanya jadi umum.", "appearance", ""),
            ("Perkecil orbnya", "appearance", "smaller"),
            ("Bikin orbnya lebih gede", "appearance", "bigger"),
            ("Kerasin dikit suaranya", "none", ""),
            ("Kerasin suaranya dikit dong", "media", "volume_up"),
            ("Kecilkan volumenya", "media", "volume_down"),
            ("Matikan suaranya", "media", "mute"),
            ("Nyalakan suaranya", "media", "unmute"),
            ("Unmute", "media", "unmute"),
            ("Lagu berikutnya", "media", "next"),
            ("Bukain aplikasi kalkulator", "open", "calc"),
            ("Tutup aplikasi Chrome", "close_app", "chrome"),
            ("Pencet tombol Subscribe", "click", "Subscribe"),
            ("Klik dua kali ikon GIMP", "double_click", "ikon GIMP"),
            ("Tolong double klik GIMP", "double_click", "GIMP"),
            ("Double-click on the Recycle Bin", "double_click", "the Recycle Bin"),
            ("Klik ikon GIMP dua kali", "none", ""),
            ("Putar lagu Smile", "play", "Smile"),
            ("Coba ganti lagunya ke Don Miguelo.", "play", "Don Miguelo"),
            ("Bukakan lagu Aminan, Power.", "play", "Aminan"),
            ("Tolong putarkan lagu Dewa 19 Kangen di YouTube dong", "play", "Dewa 19 Kangen"),
            ("Play Bohemian Rhapsody on YouTube", "play", "Bohemian Rhapsody"),
            ("Setel musik santai buat kerja", "play", "musik santai buat kerja"),
            ("Putar lagunya", "media", "play_pause"),
            ("Putar lagu yang ada di layar", "none", ""),
            ("Pencet enter", "press_key", "enter"),
            ("Buka lagi tab yang tadi ditutup dong", "press_key", "reopen_tab"),
            ("Tab sebelumnya", "press_key", "previous_tab"),
            ("Perbesar halamannya sedikit", "press_key", "zoom_in"),
            ("Zoom out", "press_key", "zoom_out"),
            ("Skrol ke bawah", "scroll", "down"),
            ("Ketikkan Halo Semua", "type_text", "Halo Semua"),
            ("Cari resep Rendang di YouTube", "open", "https://www.youtube.com/results?search_query=resep%20Rendang"),
            ("Cari resep rendang di YouTube dong", "open", "https://www.youtube.com/results?search_query=resep%20rendang"),
            ("Search for cats on YouTube", "open", "https://www.youtube.com/results?search_query=cats"),
            ("ganti warna mobil di gambar jadi merah", "none", ""),
            ("Apa warna langit", "none", ""),
            ("jangan ganti warna ke biru", "none", ""),
        ] {
            let found = parse(said);
            let (name, args) = found.unwrap_or(("none", json!({})));
            let value = args.as_object().unwrap().values().next().and_then(Value::as_str).unwrap_or_default();
            assert_eq!((name, value), (tool, what), "{said}");
        }
    }

    #[test]
    fn a_window_is_known_by_its_app() {
        for (said, how, app) in [
            ("minimize spotify", "minimize", "spotify"),
            ("maksimalkan jendela word", "maximize", "word"),
            ("geser chrome ke kiri", "left", "chrome"),
            ("snap the notepad window to the right", "right", "notepad"),
            ("pindahkan chrome ke monitor kedua", "second_monitor", "chrome"),
            ("move the spotify window to the other screen", "other_monitor", "spotify"),
            ("geser jendela ini ke layar sebelah", "other_monitor", ""),
            ("put it on my main monitor", "first_monitor", ""),
            ("move the window to monitor 2", "second_monitor", ""),
        ] {
            assert_eq!(window_named(said), Some((how, app)), "{said}");
        }
        for said in ["geser ke kiri", "geser ke bawah", "buka spotify", "maksimalkan", "pindahkan chrome ke layar"] {
            assert_eq!(window_named(said), None, "{said}");
        }
        assert_eq!(parse("Pindahkan jendela ke monitor kedua."), Some(("arrange", json!({"how": "second_monitor", "app": ""}))));
        // Not a window that is open: the model's.
        assert!(parse("Minimize the noise in this photo").is_none());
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

    #[test]
    fn everything_but_what_was_named_is_closed() {
        for (said, keep) in [
            ("Tutup semua aplikasi kecuali Chrome.", vec!["chrome"]),
            ("Tolong tutup semua kecuali Chrome, Word, dan Spotify dong", vec!["chrome", "word", "spotify"]),
            ("Close everything except Chrome and Visual Studio Code, please.", vec!["chrome", "visual studio code"]),
            ("Close all apps but the browser", vec!["browser"]),
            ("Tutup semua jendela kecuali yang ini", vec![""]),
        ] {
            assert_eq!(parse(said), Some(("close_all_but", json!({"keep": keep}))), "{said}");
        }
        for said in [
            "Jangan tutup semua aplikasi kecuali Chrome",
            "Tutup semua tab kecuali YouTube",
            "Tutup semua aplikasi kecuali tab YouTube",
            "Tutup semua aplikasi",
            "Hapus semua file kecuali skripsi",
            "Tutup semua file di Word kecuali skripsi",
        ] {
            assert!(parse(said).is_none_or(|p| p.0 != "close_all_but"), "{said}");
        }
    }

    #[test]
    fn a_command_can_be_repeated() {
        for (said, name, times) in [
            ("Scroll down three times.", "scroll", 3),
            ("Gulir ke bawah 5 kali", "scroll", 5),
            ("Go back twice", "press_key", 2),
            ("Zoom in 2 times please", "press_key", 2),
        ] {
            let (tool, args) = parse(said).unwrap();
            assert_eq!((tool, args["times"].as_u64()), (name, Some(times)), "{said}");
        }
        for said in ["Press enter 3 times", "Klik ikon GIMP dua kali", "Scroll down 50 times", "Close the tab twice"] {
            assert!(parse(said).is_none_or(|p| p.1["times"].is_null()), "{said}");
        }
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

    #[test]
    fn anything_more_goes_to_the_model() {
        for text in [
            "don't scroll down",
            "scroll down to the comments",
            "open the second video",
            "what is on my screen",
            "",
            "search for cats and open the first one",
            "click play then go full screen",
            "jangan gulir ke bawah",
            "klik putar lalu layar penuh",
            "cari file laporan saya",
        ] {
            assert!(parse(text).is_none(), "{text}");
        }
    }
}
