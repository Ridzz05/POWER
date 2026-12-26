//! The language of the conversation: English, and Indonesian too when POWER_LANGUAGE is "id".

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static BOTH: AtomicBool = AtomicBool::new(false);
static INDONESIAN: AtomicBool = AtomicBool::new(false);

/// Indonesian until English is heard.
pub fn speak_both() {
    BOTH.store(true, Relaxed);
    INDONESIAN.store(true, Relaxed);
}

pub fn both() -> bool {
    BOTH.load(Relaxed)
}

pub fn indonesian() -> bool {
    INDONESIAN.load(Relaxed)
}

/// Follow the owner's request. One word, such as "stop", says too little to change the language.
pub fn follow(request: &str, indonesian: bool) {
    if both() && request.split_whitespace().nth(1).is_some() {
        INDONESIAN.store(indonesian, Relaxed);
    }
}

pub fn pick<'a>(english: &'a str, indonesian: &'a str) -> &'a str {
    if self::indonesian() { indonesian } else { english }
}

/// For typed requests: speech is judged by its sound. None when it could be either.
pub fn guess(text: &str) -> Option<bool> {
    const INDONESIAN: [&str; 44] = [
        "ada", "aku", "apa", "apakah", "bagaimana", "berapa", "bisa", "buka", "cari", "coba", "dan", "dari", "di", "dengan", "gulir", "hapus",
        "ini", "itu", "jam", "kamu", "kasih", "ke", "kenapa", "ketik", "klik", "lagi", "layar", "lihat", "mana", "matikan", "menurutmu", "putar",
        "saya", "sekarang", "selamat", "siapa", "sudah", "terima", "tidak", "tolong", "tutup", "untuk", "ya", "yang",
    ];
    const ENGLISH: [&str; 28] = [
        "a", "and", "are", "can", "close", "do", "for", "how", "i", "in", "is", "it", "me", "my", "of", "on", "open", "please", "scroll", "search",
        "the", "to", "what", "when", "where", "who", "why", "you",
    ];
    let count = |list: &[&str]| text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| list.contains(w)).count();
    let (indonesian, english) = (count(&INDONESIAN), count(&ENGLISH));
    (indonesian != english).then_some(indonesian > english)
}

/// "Jam setengah enam" is 05:30 and "sejam" 60 minutes; a small model takes them for 06:30 and one minute.
pub fn plain_times(text: &str) -> String {
    const HOURS: [&str; 12] = ["satu", "dua", "tiga", "empat", "lima", "enam", "tujuh", "delapan", "sembilan", "sepuluh", "sebelas", "dua belas"];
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
        for (short, long) in [("%", " persen"), ("GB", " gigabyte"), ("MB", " megabyte"), ("KB", " kilobyte"), ("°C", " derajat Celsius"), ("°", " derajat")] {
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
    if n % size == 0 { head } else { format!("{head} {}", words(n % size)) }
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
            ("Harganya Rp 1.000.000, bukan Rp487.250.", "Harganya satu juta rupiah, bukan empat ratus delapan puluh tujuh ribu dua ratus lima puluh rupiah."),
            ("0812", "nol delapan satu dua"),
            ("Versi 1.2.3, MP3", "Versi satu titik dua titik tiga, MP tiga"),
            ("Tidak ada angka.", "Tidak ada angka."),
        ] {
            assert_eq!(read_out(written), said);
        }
    }

    #[test]
    fn typed_language() {
        for text in ["Tolong buka YouTube", "Aku lagi capek", "Terima kasih"] {
            assert_eq!(guess(text), Some(true), "{text}");
        }
        assert_eq!(guess("Open YouTube and search for cats"), Some(false));
        assert_eq!(guess("YouTube"), None);
    }

    #[test]
    fn the_owner_is_tuan() {
        assert_eq!(polish("Kondisi komputer Anda baik, Tuan. Mau Anda apakan?"), "Kondisi komputer Tuan baik. Mau Tuan apakan?");
        assert_eq!(polish("Andaikan bisa, Tuan."), "Andaikan bisa.");
        assert_eq!(polish("Sudah terbuka, Tuan."), "Sudah terbuka, Tuan.");
    }
}
