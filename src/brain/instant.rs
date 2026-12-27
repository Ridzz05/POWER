//! Simple commands run at once, without asking the model. Only a whole sentence matches,
//! and only when it asks for one thing.

use serde_json::{json, Value};

pub fn parse(request: &str) -> Option<(&'static str, Value)> {
    let original = request.trim().trim_end_matches(['.', '!', '?', ',']);
    let mut text = original.to_lowercase().replace(',', "");
    // Again until nothing comes off: "could you please ..." has two.
    while let Some(rest) = [
        "please ", "can you ", "could you ", "no ", "okay ", "ok ", "just ", "now ", "tolong ", "coba ", "bisa ", "bisakah ", "kamu ",
        "oke ", "sekarang ",
    ]
    .iter()
    .find_map(|lead| text.strip_prefix(lead))
    {
        text = rest.to_string();
    }
    for tail in [
        " please", " for me", " again", " a bit", " a little", " more", " now", " dong", " ya", " sekarang", " lagi", " sedikit", " saja",
        " power", " peter",
    ] {
        if let Some(rest) = text.strip_suffix(tail) {
            text = rest.to_string();
        }
    }
    if let Some(what) = ["bukakan saya ", "bukakan ", "buka website ", "buka situs "].iter().find_map(|lead| text.strip_prefix(lead)) {
        text = format!("buka {}", what.trim_start_matches("website ").trim_start_matches("situs "));
    }
    let scroll = |d: &str| Some(("scroll", json!({"direction": d})));
    let key = |k: &str| Some(("press_key", json!({"key": k})));
    let media = |a: &str| Some(("media", json!({"action": a})));
    let open = |t: &str| Some(("open", json!({"target": t})));
    let look = |c: &str| Some(("appearance", json!({"change": c})));
    // "change color to blue", "make the orb smaller", "ganti warna jadi biru"
    let wanted = [
        "change color to ", "change the color to ", "change your color to ", "change colour to ", "change the colour to ",
        "change your colour to ", "make the orb ", "make yourself ", "change the orb to ", "ganti warna jadi ", "ganti warnanya jadi ",
        "ubah warna jadi ", "ubah warnanya jadi ",
    ]
    .iter()
    .find_map(|lead| text.strip_prefix(lead));
    let wanted = wanted.map(|w| match w {
        "emas" => "gold",
        "biru" => "blue",
        "merah" => "red",
        "hijau" => "green",
        "ungu" => "purple",
        "putih" => "white",
        other => other,
    });
    if let Some(c) = wanted.filter(|w| ["bigger", "smaller"].contains(w) || crate::widget::TINTS.iter().any(|t| t.0 == *w)) {
        return look(c);
    }
    match text.as_str() {
        "open settings" | "open your settings" | "open power settings" | "buka pengaturan" | "buka pengaturanmu" => {
            Some(("open_settings", json!({})))
        }
        "bigger orb" | "perbesar orb" | "perbesar orbnya" => look("bigger"),
        "smaller orb" | "perkecil orb" | "perkecil orbnya" => look("smaller"),
        "scroll down"
        | "scroll it down"
        | "scroll the page down"
        | "page down"
        | "gulir ke bawah"
        | "scroll ke bawah"
        | "geser ke bawah"
        | "gulir turun" => scroll("down"),
        "scroll up" | "scroll it up" | "scroll the page up" | "page up" | "gulir ke atas" | "scroll ke atas" | "geser ke atas"
        | "gulir naik" => scroll("up"),
        "scroll to the top" | "go to the top" | "gulir ke paling atas" | "scroll ke paling atas" | "ke paling atas" => scroll("top"),
        "scroll to the bottom" | "go to the bottom" | "gulir ke paling bawah" | "scroll ke paling bawah" | "ke paling bawah" => {
            scroll("bottom")
        }
        "close chrome" | "close google chrome" | "exit chrome" | "exit google chrome" | "quit chrome" | "quit google chrome"
        | "close the chrome" | "tutup chrome" | "tutup google chrome" | "keluar dari chrome" | "keluar dari google chrome" => {
            Some(("close_app", json!({"app": "chrome"})))
        }
        "close calculator" | "close the calculator" | "tutup kalkulator" => Some(("close_app", json!({"app": "calculator"}))),
        "close notepad" | "close the notepad" | "tutup notepad" => Some(("close_app", json!({"app": "notepad"}))),
        "go back" | "kembali" | "kembali ke halaman sebelumnya" => key("back"),
        "close the tab" | "close tab" | "close this tab" | "tutup tab" | "tutup tab ini" | "tutup tabnya" => key("close_tab"),
        "new tab" | "open a new tab" | "tab baru" | "buka tab baru" => key("new_tab"),
        "next tab" | "tab berikutnya" | "pindah tab" => key("next_tab"),
        "refresh" | "refresh the page" | "muat ulang" | "muat ulang halaman" | "muat ulang halamannya" | "refresh halaman" => {
            key("refresh")
        }
        "press enter" | "tekan enter" => key("enter"),
        "press escape" | "tekan escape" => key("escape"),
        "press space" | "tekan spasi" => key("space"),
        "full screen" | "fullscreen" | "layar penuh" => key("fullscreen"),
        "pause" | "play" | "pause the video" | "play the video" | "pause the music" | "jeda" | "jeda videonya" | "jeda musiknya"
        | "putar videonya" | "lanjutkan videonya" => media("play_pause"),
        "volume up" | "turn it up" | "turn up the volume" | "besarkan suara" | "besarkan suaranya" | "keraskan suaranya"
        | "naikkan volume" | "naikkan volumenya" => media("volume_up"),
        "volume down"
        | "turn it down"
        | "turn down the volume"
        | "kecilkan suara"
        | "kecilkan suaranya"
        | "pelankan suaranya"
        | "turunkan volume"
        | "turunkan volumenya" => media("volume_down"),
        "mute" | "unmute" | "matikan suara" | "matikan suaranya" | "nyalakan suaranya" => media("mute"),
        "open chrome" | "open google chrome" | "buka chrome" | "buka google chrome" => open("chrome"),
        "open notepad" | "buka notepad" => open("notepad"),
        "open calculator" | "open the calculator" | "buka kalkulator" => open("calc"),
        "open file explorer" | "open explorer" | "buka file explorer" | "buka explorer" => open("explorer"),
        "open youtube" | "buka youtube" => open("https://www.youtube.com"),
        "open google" | "buka google" => open("https://www.google.com"),
        "open gmail" | "buka gmail" => open("https://mail.google.com"),
        // "search for cats and open the first one" is two requests: the model takes those.
        _ if [" and ", " then ", " dan ", " lalu ", " terus ", " kemudian "]
            .iter()
            .any(|w| text.trim_start_matches("open youtube and ").trim_start_matches("buka youtube dan ").contains(w)) =>
        {
            None
        }
        _ => {
            // The words after the command keep their original capitals.
            let rest = |prefix: &str| {
                let found = text.strip_prefix(prefix)?;
                let lower = original.to_lowercase();
                let at = lower.rfind(found)?;
                Some(original.get(at..).unwrap_or(found).to_string())
            };
            for prefix in [
                "search youtube for ", "open youtube and search for ", "open youtube and search ", "open youtube and type ",
                "cari di youtube ", "buka youtube dan cari ",
            ] {
                if let Some(q) = rest(prefix) {
                    let q = q.trim_matches(['"', '\'']);
                    return open(&format!("https://www.youtube.com/results?search_query={}", crate::tools::encode(q)));
                }
            }
            if let Some(q) = rest("search for ").or_else(|| rest("google ")).or_else(|| rest("cari di google ")) {
                return Some(("web_search", json!({"query": q})));
            }
            if let Some(t) = rest("click on ").or_else(|| rest("click ")).or_else(|| rest("klik ")) {
                return Some(("click", json!({"target": t})));
            }
            rest("type ").or_else(|| rest("ketik ")).map(|t| ("type_text", json!({"text": t})))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_commands_skip_the_model() {
        assert_eq!(parse("No, just scroll down again.").unwrap().1["direction"], "down");
        assert_eq!(parse("Open your settings.").unwrap().0, "open_settings");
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
