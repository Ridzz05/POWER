//! The language of the conversation: English, and one more when POWER_LANGUAGE is "id" or "zh".

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};

use crate::text;

const ID: u8 = 1;
const ZH: u8 = 2;

/// The second language, if any, and whether it is the one being spoken.
static EXTRA: AtomicU8 = AtomicU8::new(0);
static OTHER: AtomicBool = AtomicBool::new(false);

/// Indonesian until English is heard.
pub fn speak_both() {
    EXTRA.store(ID, Relaxed);
    OTHER.store(true, Relaxed);
}

/// English until Mandarin is heard.
pub fn speak_chinese_too() {
    EXTRA.store(ZH, Relaxed);
}

pub fn both() -> bool {
    EXTRA.load(Relaxed) != 0
}

/// Whether Indonesian is the second language, spoken now or not.
pub fn indonesian_enabled() -> bool {
    EXTRA.load(Relaxed) == ID
}

pub fn chinese_enabled() -> bool {
    EXTRA.load(Relaxed) == ZH
}

pub fn indonesian() -> bool {
    OTHER.load(Relaxed) && EXTRA.load(Relaxed) == ID
}

pub fn chinese() -> bool {
    OTHER.load(Relaxed) && chinese_enabled()
}

/// Speaking the second language.
pub fn other() -> bool {
    OTHER.load(Relaxed)
}

pub fn set(other: bool) {
    OTHER.store(both() && other, Relaxed);
}

pub fn is_han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9fff}')
}

pub fn has_han(text: &str) -> bool {
    text.chars().any(is_han)
}

/// Follow the owner's request. `sound`: what its sound was taken for, None when it was typed.
pub fn follow(request: &str, sound: Option<bool>) {
    // English comes first: only Chinese characters make it Mandarin, and only for that request.
    set(if chinese_enabled() { has_han(request) } else { language_of(request, sound, indonesian()) });
}

/// The words decide; one stray word or the name of a website does not change the language, however it sounded.
fn language_of(request: &str, sound: Option<bool>, now: bool) -> bool {
    let length = request.split_whitespace().count();
    // The latest clear sentence counts: "Thank you. Tolong buka YouTube."
    let clear = request.split(['.', '!', '?']).rev().map(evidence).find(|e| e.abs() >= 2);
    match clear.unwrap_or_else(|| evidence(request)) {
        _ if length < 2 => now,
        2.. => true,
        ..=-2 => false,
        0 => sound.filter(|_| length >= 4).unwrap_or(now),
        one if sound.is_none_or(|s| s == (one > 0)) => one > 0,
        _ => now,
    }
}

/// Like `pick`, for the few sentences that are also written in Mandarin.
pub fn say<'a>(english: &'a str, indonesian: &'a str, mandarin: &'a str) -> &'a str {
    if chinese() {
        mandarin
    } else {
        pick(english, indonesian)
    }
}

/// `pick` for sentences with something filled in, as in `format!`.
#[macro_export]
macro_rules! pick {
    ($english:literal, $indonesian:literal) => {
        if $crate::lang::indonesian() {
            format!($indonesian)
        } else {
            format!($english)
        }
    };
}

pub fn pick<'a>(english: &'a str, indonesian: &'a str) -> &'a str {
    if self::indonesian() {
        indonesian
    } else {
        english
    }
}

/// Common words counted: above zero it is Indonesian, below zero English.
pub fn evidence(text: &str) -> i32 {
    const INDONESIAN: &[&str] = &[
        "ada", "adalah", "akan", "aku", "anda", "apa", "apakah", "bagaimana", "bahasa", "baik", "batalkan", "belum", "benar", "berapa",
        "bisa", "buatkan", "buka", "bukakan", "bukan", "cari", "carikan", "coba", "dan", "dari", "dengan", "di", "gulir", "hapus", "hari",
        "ingat", "ingatkan", "ini", "itu", "jam", "jangan", "kalau", "kamu", "kasih", "ke", "kenapa", "ketik", "klik", "lagi", "lagu",
        "layar", "lihat", "maaf", "malam", "mana", "menurutmu", "nanti", "pagi", "pakai", "pasang", "pengingat", "putar", "saja", "saya",
        "sekarang", "selalu", "selamat", "semua", "siang", "siapa", "sore", "sudah", "telah", "terima", "tidak", "tolong", "tuan",
        "tuliskan", "tutup", "untuk", "ya", "yang", "karena", "atau", "dalam", "pada", "juga", "sangat", "oleh", "seperti", "lebih",
        "dapat", "memiliki", "sekitar", "siap", "terbuka", "kota", "menit", "bahwa", "mau", "masuk", "lanjut", "lanjutkan", "ganti", "cek",
        "lagunya", "tutupkan", "cukup", "aja", "bantu", "berhenti", "besarkan", "besok", "bikin", "biru", "buat", "ceritakan", "dong",
        "emas", "gak", "gimana", "hijau", "jadi", "jeda", "jelaskan", "kapan", "kecilkan", "kembali", "matikan", "menjadi", "merah",
        "naikkan", "nggak", "perbesar", "perkecil", "putih", "suara", "suaranya", "tekan", "tentang", "turunkan", "ubah", "udah", "ungu",
        "warna", "warnanya",
    ];
    const ENGLISH: &[&str] = &[
        "a", "about", "all", "am", "an", "and", "any", "are", "be", "been", "can", "cancel", "close", "do", "for", "from", "good", "has",
        "have", "how", "i", "in", "is", "it", "me", "morning", "my", "not", "now", "of", "off", "on", "open", "or", "please", "read",
        "remind", "reminders", "right", "scroll", "search", "set", "show", "sir", "tell", "thank", "thanks", "that", "the", "there",
        "this", "to", "turn", "was", "what", "when", "where", "which", "who", "why", "will", "with", "would", "yes", "you", "your",
        "evening", "change", "color", "colour", "make",
    ];
    text::words(&text.to_lowercase()).iter().map(|w| INDONESIAN.contains(w) as i32 - ENGLISH.contains(w) as i32).sum()
}

/// Is this answer in the other language? Not when the owner asked about that language; quotations do not count.
pub fn is_wrong(reply: &str, request: &str) -> bool {
    if chinese_enabled() {
        let asked = text::said(request).to_lowercase();
        let about = ["english", "chinese", "mandarin", "英语", "英文", "中文"].iter().any(|w| asked.contains(w));
        let own: String = reply.split(['"', '“', '”']).step_by(2).collect::<Vec<_>>().join(" ");
        return !about && !own.trim().is_empty() && has_han(&own) != chinese();
    }
    let (other, sign) = if indonesian() { (["inggris", "english"], -1) } else { (["indonesia", "indonesian"], 1) };
    let request = text::said(request).to_lowercase();
    let own: String = reply.split(['"', '“', '”']).step_by(2).collect::<Vec<_>>().join(" ");
    both() && !text::words(&request).iter().any(|w| other.contains(w)) && evidence(&own) * sign > 0
}

/// "Jam setengah enam" is 05:30 and "sejam" 60 minutes; a small model takes them for 06:30 and one minute.
pub fn plain_times(text: &str) -> String {
    const HOURS: [&str; 12] =
        ["satu", "dua", "tiga", "empat", "lima", "enam", "tujuh", "delapan", "sembilan", "sepuluh", "sebelas", "dua belas"];
    let mut words: Vec<String> = text.split(' ').map(str::to_string).collect();
    let bare = |w: &str| w.trim_end_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let mut at = 0;
    while at + 1 < words.len() {
        if at + 2 < words.len() && matches!(bare(&words[at]).as_str(), "jam" | "pukul") && bare(&words[at + 1]) == "setengah" {
            let twelve = bare(&words[at + 2]) == "dua" && words.get(at + 3).is_some_and(|w| bare(w) == "belas");
            let last = if twelve { at + 3 } else { at + 2 };
            let hour = bare(&words[last]);
            let hour = if twelve { Some(12) } else { hour.parse().ok().or_else(|| HOURS.iter().position(|h| *h == hour).map(|i| i + 1)) };
            if let Some(hour) = hour.filter(|h| (1..=12).contains(h)) {
                let mark = words[last].trim_start_matches(char::is_alphanumeric).to_string();
                words.splice(at + 1..=last, [format!("{:02}:30{mark}", if hour == 1 { 12 } else { hour - 1 })]);
            }
        }
        let minutes = match (bare(&words[at]).as_str(), bare(&words[at + 1]).as_str()) {
            ("setengah", "jam") => "30 menit",
            ("seperempat", "jam") => "15 menit",
            _ => "",
        };
        if !minutes.is_empty() {
            let mark = words[at + 1].trim_start_matches(char::is_alphanumeric).to_string();
            words.splice(at..=at + 1, [format!("{minutes}{mark}")]);
        }
        at += 1;
    }
    for word in &mut words {
        if bare(word) == "sejam" {
            *word = format!("60 menit{}", word.trim_start_matches(char::is_alphanumeric));
        }
    }
    words.join(" ")
}

/// "Anda" is correct but distant beside "Tuan"; a small model mixes the two whatever it is told.
pub fn polish(reply: &str) -> String {
    if !reply.contains("Anda") {
        return reply.into();
    }
    // "Komputer Anda sehat, Tuan." becomes "Komputer Tuan sehat."
    let reply = reply.replace(", Tuan", "");
    let mut out = String::new();
    let mut rest = reply.as_str();
    while let Some(at) = rest.find("Anda") {
        let after = &rest[at + 4..];
        let whole = !rest[..at].ends_with(char::is_alphanumeric) && !after.starts_with(char::is_alphanumeric);
        out += &rest[..at];
        out += if whole { "Tuan" } else { "Anda" };
        rest = after;
    }
    out + rest
}

/// Indonesian text as it is said: the voice stumbles over digits and units.
pub fn read_out(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(|c: char| c.is_ascii_digit()) {
        out += &rest[..at];
        rest = &rest[at..];
        // Digits, with separators only between them: "18,4", "1.250", "23:05".
        let bytes = rest.as_bytes();
        let digit = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
        let end = (1..).find(|&i| !digit(i) && !(matches!(bytes.get(i), Some(b'.' | b',' | b':')) && digit(i + 1))).unwrap_or(1);
        let clock = matches!(out.split_whitespace().last().map(str::to_lowercase).as_deref(), Some("pukul" | "jam"));
        let rupiah = out.trim_end().ends_with("Rp");
        if rupiah {
            out.truncate(out.trim_end().len() - 2);
        } else if out.ends_with(|c: char| c.is_alphanumeric()) {
            out.push(' ');
        }
        out += &number(&rest[..end], clock);
        if rupiah {
            out += " rupiah";
        }
        rest = &rest[end..];
        let unit = rest.trim_start();
        for (short, long) in
            [("%", " persen"), ("GB", " gigabyte"), ("MB", " megabyte"), ("KB", " kilobyte"), ("°C", " derajat Celsius"), ("°", " derajat")]
        {
            let Some(after) = unit.strip_prefix(short) else { continue };
            if !after.starts_with(|c: char| c.is_alphanumeric()) {
                out += long;
                rest = after;
                break;
            }
        }
        if rest.starts_with(|c: char| c.is_alphanumeric()) {
            out.push(' ');
        }
    }
    out + rest
}

fn number(digits: &str, clock: bool) -> String {
    let parts: Vec<&str> = digits.split(['.', ',', ':']).collect();
    let one_by_one = |s: &str| s.bytes().map(|b| words((b - b'0') as u64)).collect::<Vec<_>>().join(" ");
    let whole = |s: &str| match s.parse() {
        Ok(n) if s.len() <= 12 && (s.len() == 1 || !s.starts_with('0')) => words(n),
        _ => one_by_one(s),
    };
    if let ([hour, minute], true) = (&parts[..], clock || digits.contains(':')) {
        let (hour, minute) = (words(hour.parse().unwrap_or(0)), minute.parse().unwrap_or(0));
        return if minute == 0 { hour } else { format!("{hour} lewat {}", words(minute)) };
    }
    // "1.250" is a thousand and more; "18.4" is a decimal written the English way.
    if parts.len() > 1 && !digits.contains([',', ':']) && parts[1..].iter().all(|p| p.len() == 3) {
        return whole(&parts.concat());
    }
    match digits.rsplit_once(',').or_else(|| digits.split_once('.')) {
        Some((before, after)) if after.bytes().all(|b| b.is_ascii_digit()) => {
            format!("{} koma {}", whole(&before.replace('.', "")), one_by_one(after))
        }
        Some(_) => parts.iter().map(|p| whole(p)).collect::<Vec<_>>().join(" titik "),
        None => whole(digits),
    }
}

fn words(n: u64) -> String {
    const ONES: [&str; 12] = ["nol", "satu", "dua", "tiga", "empat", "lima", "enam", "tujuh", "delapan", "sembilan", "sepuluh", "sebelas"];
    // "seratus" and "seribu", but "satu juta".
    let (size, name) = match n {
        0..12 => return ONES[n as usize].into(),
        12..20 => return format!("{} belas", ONES[n as usize - 10]),
        20..100 => (10, "puluh"),
        100..1000 => (100, "ratus"),
        1000..1_000_000 => (1000, "ribu"),
        1_000_000..1_000_000_000 => (1_000_000, "juta"),
        _ => (1_000_000_000, "miliar"),
    };
    let head = if n / size == 1 && size < 1_000_000 { format!("se{name}") } else { format!("{} {name}", words(n / size)) };
    if n.is_multiple_of(size) {
        head
    } else {
        format!("{head} {}", words(n % size))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_past_in_indonesian_counts_to_the_next_hour() {
        assert_eq!(plain_times("Bangunkan saya jam setengah enam."), "Bangunkan saya jam 05:30.");
        assert_eq!(plain_times("jam setengah dua belas siang"), "jam 11:30 siang");
        assert_eq!(plain_times("Jam setengah 1, ya"), "Jam 12:30, ya");
        assert_eq!(plain_times("Setengah jam lagi"), "30 menit lagi");
        assert_eq!(plain_times("Ingatkan sejam lagi, ya"), "Ingatkan 60 menit lagi, ya");
        assert_eq!(plain_times("timer setengah jam."), "timer 30 menit.");
    }

    #[test]
    fn numbers_are_read_as_words() {
        for (written, said) in [
            ("Memori 18,4 dari 31.8 GB.", "Memori delapan belas koma empat dari tiga puluh satu koma delapan gigabyte."),
            ("CPU 7%, menyala 33 jam.", "CPU tujuh persen, menyala tiga puluh tiga jam."),
            ("Sekarang pukul 23.05.", "Sekarang pukul dua puluh tiga lewat lima."),
            ("Jam 09:00 tepat", "Jam sembilan tepat"),
            ("Ada 1.250 file, 101 di antaranya baru.", "Ada seribu dua ratus lima puluh file, seratus satu di antaranya baru."),
            ("Tahun 2026", "Tahun dua ribu dua puluh enam"),
            (
                "Harganya Rp 1.000.000, bukan Rp487.250.",
                "Harganya satu juta rupiah, bukan empat ratus delapan puluh tujuh ribu dua ratus lima puluh rupiah.",
            ),
            ("0812", "nol delapan satu dua"),
            ("Versi 1.2.3, MP3", "Versi satu titik dua titik tiga, MP tiga"),
            ("Tidak ada angka.", "Tidak ada angka."),
        ] {
            assert_eq!(read_out(written), said);
        }
    }

    #[test]
    fn the_language_is_that_of_the_whole_request() {
        const ID: bool = true;
        const EN: bool = false;
        for (request, sound, before, after) in [
            // Said in two parts, the last of which sounded English.
            ("Bukakan saya website YouTube.", Some(EN), ID, ID),
            ("Tolong tutup aplikasi. Websites are yeah.", Some(EN), ID, ID),
            ("Thank you, Power. Tolong klik My Mix di Youtube saya.", Some(EN), EN, ID),
            ("Selamat malam, Power. What time is it?", Some(ID), ID, EN),
            ("Hello power.", Some(EN), ID, ID),
            ("Buka YouTube.", Some(EN), ID, ID),
            ("Website YouTube", Some(EN), ID, ID),
            ("Putar lagu The Sound of Silence", Some(ID), ID, ID),
            ("Hmm.", Some(EN), ID, ID),
            ("Masuk. Pass it.", Some(EN), ID, ID),
            ("Aku lagi capek", None, EN, ID),
            ("Terima kasih", Some(ID), EN, ID),
            ("Ganti ke warna emas", Some(EN), EN, ID),
            ("Besarkan suaranya", Some(EN), EN, ID),
            // And the other way round.
            ("Open YouTube and search for cats", Some(EN), ID, EN),
            ("What time is it?", Some(ID), ID, EN),
            ("Cancel all reminders", None, ID, EN),
            ("Open YouTube.", Some(EN), ID, EN),
            ("Open Tokopedia.", Some(ID), EN, EN),
            ("YouTube", Some(ID), EN, EN),
            ("Search for nasi goreng", Some(ID), EN, EN),
        ] {
            assert_eq!(language_of(request, sound, before), after, "{request}");
        }
        assert!(evidence("I've opened the YouTube website for you, sir.") <= -2);
        assert!(evidence("Saya sudah klik playlist dengan gambar smile, Tuan.") >= 2);
    }

    #[test]
    fn mandarin_is_told_by_its_characters() {
        assert!(has_han("打开 YouTube") && !has_han("open YouTube, please"));
    }

    #[test]
    fn the_owner_is_tuan() {
        assert_eq!(polish("Kondisi komputer Anda baik, Tuan. Mau Anda apakan?"), "Kondisi komputer Tuan baik. Mau Tuan apakan?");
        assert_eq!(polish("Andaikan bisa, Tuan."), "Andaikan bisa.");
        assert_eq!(polish("Sudah terbuka, Tuan."), "Sudah terbuka, Tuan.");
    }
}
