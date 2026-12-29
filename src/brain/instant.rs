//! Simple commands run at once, without asking the model. Only a whole sentence matches,
//! and only when it asks for one thing.

mod files;
mod phrases;
mod quoted;
mod settings;
mod sound;
mod tabs;
mod windows;

use serde_json::{json, Value};

pub use self::settings::{bypass_wanted, follow_up_wanted};
use crate::tools;

/// A tool and its arguments.
type Command = (&'static str, Value);

fn words(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect()
}

fn has(words: &[&str], list: &[&str]) -> bool {
    words.iter().any(|w| list.contains(w))
}

/// What follows the first of `leads` that `text` begins with.
fn after<'a>(text: &'a str, leads: &[&str]) -> Option<&'a str> {
    leads.iter().find_map(|lead| text.strip_prefix(lead))
}

pub fn parse(request: &str) -> Option<Command> {
    let original = request.trim().trim_end_matches(['.', '!', '?', ',']);
    let text = &misheard(&one_verb(bare(original)));
    if let Some(command) = repeated(text) {
        return Some(command);
    }
    // The order counts: "matikan suara Spotify" is about its sound, "tutup semua kecuali ..." about no single app.
    let known = settings::look(text)
        .or_else(|| sound::amount(text))
        .or_else(|| phrases::whole(text))
        .or_else(|| sound::volume(text))
        .or_else(|| windows::all_but(text, original))
        .or_else(|| settings::language(text))
        .or_else(|| settings::pairing(text))
        .or_else(|| tabs::numbered(text));
    if known.is_some() || is_two_requests(text) {
        return known;
    }
    tabs::others(text)
        .or_else(|| windows::arrange(text))
        .or_else(|| tabs::titled(text))
        .or_else(|| files::wanted(text))
        .or_else(|| quoted::wanted(text, original))
}

/// Without the politeness around it.
fn bare(original: &str) -> String {
    let leads = [
        "please ", "can you ", "could you ", "no ", "okay ", "ok ", "just ", "now ", "tolong ", "coba ", "bisa ", "bisakah ", "kamu ",
        "oke ", "sekarang ", "mohon ", "silakan ", "saya mau ", "aku mau ", "saya ingin ", "ayo ", "eh ", "power ",
    ];
    let tails = [
        " please", " for me", " again", " a bit", " a little", " more", " now", " dong", " ya", " sekarang", " lagi", " sedikit", " saja",
        " power", " peter", " deh", " nih", " aja", " dikit", " tuan", " untuk saya", " buat saya",
    ];
    let lower = original.to_lowercase().replace(',', "");
    let mut text = lower.as_str();
    // Again until nothing comes off: "could you please ..." has two.
    while let Some(rest) = after(text, &leads) {
        text = rest;
    }
    while let Some(rest) = tails.iter().find_map(|tail| text.strip_suffix(tail)) {
        text = rest;
    }
    text.into()
}

/// "Bukakan saya website YouTube" is "buka youtube": one form of each verb.
fn one_verb(text: String) -> String {
    for (verb, spoken) in [
        ("buka ", &["bukakan saya ", "bukakan ", "bukain ", "buka "][..]),
        ("tutup ", &["tutupkan ", "tutupin ", "tutup "]),
        ("scroll ", &["skrol ", "scroll "]),
        ("klik ", &["klikkan ", "klik pada ", "klik di ", "tekan tombol ", "pencet tombol ", "klik "]),
        ("tekan ", &["pencet ", "tekan "]),
        ("ketik ", &["ketikkan ", "ketikin ", "ketik "]),
    ] {
        if let Some(what) = after(&text, spoken) {
            let kind = after(what, &["website ", "situs ", "aplikasi "]).filter(|_| matches!(verb, "buka " | "tutup "));
            return format!("{verb}{}", kind.unwrap_or(what));
        }
    }
    text
}

/// "Scroll down three times", "mundur 2 kali", for what may be done several times.
fn repeated(text: &str) -> Option<Command> {
    let (command, times) = if let Some(command) = text.strip_suffix(" twice") {
        (command, 2)
    } else {
        let (command, times) = text.strip_suffix(" times").or_else(|| text.strip_suffix(" kali"))?.rsplit_once(' ')?;
        (command, tools::answers::number(times, true).filter(|n| n.fract() == 0.0 && (1.0..=10.0).contains(n))? as u64)
    };
    let (name, mut args) = parse(command)?;
    let may = name == "scroll" || args["key"].as_str().is_some_and(|key| tools::REPEATABLE.contains(&key));
    may.then(|| {
        args["times"] = json!(times);
        (name, args)
    })
}

/// "Search for cats and open the first one": the model takes those.
fn is_two_requests(text: &str) -> bool {
    let text = text.trim_start_matches("open youtube and ").trim_start_matches("buka youtube dan ");
    [" and ", " then ", " dan ", " lalu ", " terus ", " kemudian "].iter().any(|w| text.contains(w))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_commands_skip_the_model() {
        assert_eq!(parse("No, just scroll down again.").unwrap().1["direction"], "down");
        assert_eq!(parse("Open your settings.").unwrap().0, "open_settings");
        for said in ["Upsetting Power.", "Tetap setting power.", "Tutup, setting Power."] {
            assert_eq!(parse(said).map(|p| p.0), Some("close_settings"), "{said}");
        }
        for (said, tool) in [("Tutup, tap.", "press_key"), ("Tutup that browser smile.", "close_tab"), ("Scroll kebawah.", "scroll")] {
            assert_eq!(parse(said).map(|p| p.0), Some(tool), "{said}");
        }
        assert!(parse("Tetap di sini").is_none() && parse("tutup tak apa apa").is_none());
        assert!(parse("open windows settings").is_none());
        assert_eq!(parse("Open Google Chrome.").unwrap().1["target"], "chrome");
        assert_eq!(parse("Tolong gulir ke bawah lagi, ya.").unwrap().1["direction"], "down");
        for text in ["Bukakan saya YouTube Power.", "Bukakan saya website YouTube.", "Buka situs YouTube"] {
            assert_eq!(parse(text).unwrap().1["target"], "https://www.youtube.com", "{text}");
        }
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
