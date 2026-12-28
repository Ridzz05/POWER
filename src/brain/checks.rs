//! What a request is about, judged by its words: a small model misses some of this.

use serde_json::Value;

use crate::widget::tint_named;

/// Does `reply` say that a reminder is set when nothing was done in this exchange? `exchange` begins with the request.
pub fn promises_reminder(exchange: &[Value], reply: &str) -> bool {
    let (request, reply) = (exchange[0]["content"].as_str().unwrap_or_default().to_lowercase(), reply.to_lowercase());
    let about = |text: &str| ["ingatkan", "pengingat", "remind", "timer"].iter().any(|w| text.contains(w));
    let timed = request.contains(|c: char| c.is_ascii_digit()) || request.contains("jam ") || request.contains("menit");
    let acted = exchange.iter().any(|m| m["role"] == "tool");
    !acted && about(&reply) && !reply.trim_end().ends_with('?') && (about(&request) || timed)
}

pub fn asks_for_reminder(request: &str) -> bool {
    let request = request.to_lowercase();
    request.contains(|c: char| c.is_ascii_digit())
        || [
            "ingat", "timer", "alarm", "bangunkan", "kabari", "tahu", "menit", "detik", "jam ", "nanti", "besok", "lusa", "remind",
            "wake me", "tell me", "let me know", "minute", "hour", "second", "tomorrow", "tonight",
        ]
        .iter()
        .any(|w| request.contains(w))
}

/// "Wake me up at 7 AM", with an alarm set already: a small model may only read out the list.
pub fn sets_reminder(request: &str) -> bool {
    let lower = request.to_lowercase();
    lower.contains(|c: char| c.is_ascii_digit())
        && !lower.trim_end().ends_with('?')
        && ["wake me", "remind me", "bangunkan", "bangunin", "ingatkan", "ingetin"].iter().any(|w| lower.contains(w))
        && !asks_to_cancel(request)
}

/// Without one of these words the owner wants no reminder gone: a new one does not replace the old.
pub fn asks_to_cancel(request: &str) -> bool {
    let request = request.to_lowercase();
    [
        "cancel", "remove", "delete", "clear", "forget", "stop", "off", "drop", "no longer", "don't", "not ", "instead", "change", "move",
        "replace", "reschedule", "only", "get rid", "batal", "hapus", "matikan", "hentikan", "buang", "jangan", "nggak", "gak", "tidak",
        "bukan", "ganti", "ubah", "pindah", "geser", "undur", "majukan", "jadi", "saja", "aja",
    ]
    .iter()
    .any(|w| request.contains(w))
}

/// Does `reply` say that an app was closed when no tool ran? A tab is not an app.
pub fn claims_close(exchange: &[Value], reply: &str) -> bool {
    let (request, reply) = (exchange[0]["content"].as_str().unwrap_or_default().to_lowercase(), reply.to_lowercase());
    let has = |text: &str, list: &[&str]| text.split(|c: char| !c.is_alphanumeric()).any(|w| list.contains(&w));
    !exchange.iter().any(|m| m["role"] == "tool")
        && has(&request, &["close", "quit", "exit", "tutup", "tutupkan", "keluar"])
        && !has(&request, &["tab", "tabs", "tabnya"])
        && has(&reply, &["closed", "ditutup", "tertutup", "tutup"])
        && !reply.trim_end().ends_with('?')
}

/// Does `reply` say that the orb was changed when no tool ran? Then what it should be changed to, if that was said.
pub fn claims_look(exchange: &[Value], reply: &str) -> Option<Option<&'static str>> {
    let request = exchange[0]["content"].as_str().unwrap_or_default().split("\n(").next().unwrap_or_default().to_lowercase();
    let reply = reply.to_lowercase();
    let words = |text: &str| text.split(|c: char| !c.is_alphanumeric()).map(str::to_string).collect::<Vec<_>>();
    let (asked, said) = (words(&request), words(&reply));
    let has = |text: &[String], list: &[&str]| text.iter().any(|w| list.contains(&w.as_str()));
    let about = ["warna", "warnanya", "warnamu", "color", "colour", "orb", "orbnya", "hologram"];
    let claims = !exchange.iter().any(|m| m["role"] == "tool")
        && has(&asked, &about)
        && has(&asked, &["ganti", "ubah", "berubah", "jadikan", "buat", "bikin", "change", "turn", "turns", "make", "set"])
        && has(&said, &["mengubah", "diubah", "ubah", "mengganti", "diganti", "ganti", "berubah", "changed", "change", "turned", "set"])
        && !has(&said, &["tidak", "belum", "maaf", "not", "cannot", "can", "sorry", "unable"])
        && !reply.trim_end().ends_with('?');
    claims.then(|| asked.iter().rev().find_map(|w| tint_named(w)))
}

/// The last request may ask for two things.
pub fn has_more(history: &[Value]) -> bool {
    let request = history.iter().rfind(|m| m["role"] == "user").and_then(|m| m["content"].as_str()).unwrap_or_default().to_lowercase();
    [" and ", " then ", " dan ", " lalu ", " terus ", " kemudian "].iter().any(|w| request.contains(w))
}

/// What a web page or the screen says must not make Power do things: once it was read for a question, nothing is
/// done. `exchange` begins with the owner's request.
pub fn only_reading(exchange: &[Value], name: &str) -> bool {
    let called = |tool: &str| exchange.iter().any(|m| m["tool_calls"].to_string().contains(&format!(r#""name":"{tool}""#)));
    let request = exchange[0]["content"].as_str().unwrap_or_default().split("\n(").next().unwrap_or_default().trim();
    // A command may need a look first ("skip the ad"), so the screen only counts when nothing but an answer is wanted.
    let question = asks_about_screen(request) || request.ends_with('?') && !asks_to_act(request);
    !matches!(name, "look" | "look_up") && !has_more(exchange) && (called("look_up") || called("look") && question)
}

/// A question whose answer changes from day to day: a model only knows an old one, and may not say so.
fn is_news(words: &[&str]) -> bool {
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let acts = has(&[
        "buka", "bukakan", "cari", "carikan", "putar", "klik", "ketik", "ingatkan", "tutup", "open", "search", "play", "click", "type",
        "remind", "close", "ingat", "remember", "jam", "pukul", "tanggal", "time", "date", "umur", "kamu", "you", "saya", "my",
    ]);
    let asks = has(&["siapa", "kapan", "berapa", "apa", "who", "when", "what", "how"]);
    !acts
        && (has(&["berita", "kurs", "klasemen", "news", "headlines"])
            || asks
                && words.iter().filter(|w| !w.is_empty()).count() > 2
                && has(&[
                    "harga", "skor", "saham", "price", "score", "sekarang", "terbaru", "terakhir", "latest", "current", "currently", "now",
                ]))
}

/// The tool without which a request can only be guessed at.
pub fn needed(request: &str) -> Option<&'static str> {
    let request = request.to_lowercase().replace("layar penuh", "").replace("full screen", "");
    let words: Vec<&str> = request.split(|c: char| !c.is_alphanumeric()).collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    if has(&["screen", "layar", "layarku", "layarnya"]) {
        Some("look")
    } else if has(&["cpu", "ram", "memori", "memory", "prosesor", "processor", "uptime", "baterai", "baterainya", "battery"])
        || has(&["kondisi", "keadaan", "status", "kabar"])
            && has(&["komputer", "komputerku", "pc", "laptop", "sistem", "system", "computer"])
    {
        Some("system_status")
    } else if is_news(&words) {
        Some("look_up")
    } else {
        None
    }
}

fn asks_to_act(request: &str) -> bool {
    let acts = [
        "click", "open", "scroll", "type", "close", "press", "search", "play", "remind", "klik", "buka", "gulir", "ketik", "tutup",
        "tekan", "cari", "putar", "ingatkan",
    ];
    request.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| acts.contains(&w))
}

/// A question about what is on the screen, with nothing to be done there.
pub fn asks_about_screen(request: &str) -> bool {
    needed(request) == Some("look") && !asks_to_act(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_reminder_neither_cancels_nor_lists() {
        for said in ["Wake me up at 7 AM.", "Bangunkan saya jam 7 pagi", "Remind me at 9 to call the bank"] {
            assert!(!asks_to_cancel(said) && sets_reminder(said), "{said}");
        }
        for said in ["Right, so remove the 19.", "Hapus yang jam 7 malam", "Cancel the timer", "Make it 8 instead", "Don't wake me at 7"] {
            assert!(asks_to_cancel(said) && !sets_reminder(said), "{said}");
        }
        assert!(!sets_reminder("What will you remind me of at 7?"));
    }
    use serde_json::json;

    #[test]
    fn what_was_read_does_not_act() {
        let after = |said: &str, read: &str| {
            [json!({"role": "user", "content": said}), json!({"role": "assistant", "tool_calls": [{"function": {"name": read}}]})]
        };
        assert!(only_reading(&after("What is on my screen?", "look"), "open"));
        assert!(only_reading(&after("Apa isi layar ini", "look"), "type_text"));
        assert!(only_reading(&after("Siapa presiden sekarang?", "look_up"), "open"));
        assert!(!only_reading(&after("What is on my screen?", "look"), "look"));
        assert!(!only_reading(&after("Skip iklannya", "look"), "click"));
        assert!(!only_reading(&after("Look at the screen and click Sign in", "look"), "click"));
        assert!(!only_reading(&after("Can you close this?", "look"), "close_tab"));
    }

    #[test]
    fn an_unclosed_app_is_noticed() {
        let asked = |text: &str| json!({"role": "user", "content": text});
        assert!(claims_close(&[asked("Close calculator.")], "Closed the Calculator."));
        assert!(!claims_close(&[asked("Close this tab.")], "Closed the tab."));
        assert!(!claims_close(&[asked("Close Chrome."), json!({"role": "tool", "content": "Closed chrome."})], "Closed."));
        assert!(!claims_close(&[asked("Is the shop closed?")], "It is closed today."));
    }

    #[test]
    fn an_unchanged_colour_is_noticed() {
        let asked = |text: &str| [json!({"role": "user", "content": format!("{text}\n(Jawab dalam bahasa Indonesia.)")})];
        // All of these were said to it, and nothing changed.
        let purple = asked("and I'll see you next time. Ganti ke warna ungu power");
        assert_eq!(claims_look(&purple, "Saya akan mengubah warna Power menjadi ungu, Tuan."), Some(Some("purple")));
        assert_eq!(claims_look(&asked("Turns color to red power."), "Changed to red, sir."), Some(Some("red")));
        assert_eq!(claims_look(&asked("berubah warna ke warna"), "Sudah diubah warna menjadi biru, Tuan."), Some(None));
        assert_eq!(claims_look(&asked("ubah warna ke kuasa gila"), "Maaf Tuan, saya tidak mengerti warna itu."), None);
        assert_eq!(claims_look(&asked("Apa warna langit?"), "Biru, Tuan."), None);
        let done = [purple[0].clone(), json!({"role": "tool", "content": "Changed."})];
        assert_eq!(claims_look(&done, "Sudah diubah, Tuan."), None);
    }

    #[test]
    fn an_empty_promise_is_noticed() {
        let asked = |text: &str| json!({"role": "user", "content": text});
        assert!(promises_reminder(&[asked("Nanti jam 8 malam.")], "Baik, Tuan. Saya akan mengingatkan Tuan pukul 20:00."));
        assert!(!promises_reminder(&[asked("Ingatkan saya beli susu.")], "Jam berapa saya ingatkan, Tuan?"));
        assert!(!promises_reminder(&[asked("Terima kasih.")], "Sama-sama, nanti saya ingatkan."));
        assert!(!promises_reminder(&[asked("Timer 5 menit."), json!({"role": "tool", "content": "Set."})], "Timernya sudah menyala."));
    }

    #[test]
    fn a_greeting_is_not_a_reminder() {
        assert!(!asks_for_reminder("Selamat. malam") && !asks_for_reminder("Good evening."));
        assert!(asks_for_reminder("Ingatkan saya beli susu") && asks_for_reminder("Pukul 8") && asks_for_reminder("Wake me up at six"));
    }

    #[test]
    fn facts_are_looked_up_first() {
        assert_eq!(needed("Apa yang ada di layar saya?"), Some("look"));
        assert_eq!(needed("What is on my screen"), Some("look"));
        assert_eq!(needed("bagaimana kondisi komputer saya?"), Some("system_status"));
        assert_eq!(needed("Buat jadi layar penuh"), None);
        for news in [
            "Siapa presiden Amerika sekarang?",
            "Ada berita apa hari ini?",
            "Berapa harga emas hari ini?",
            "What is the latest version of Rust?",
        ] {
            assert_eq!(needed(news), Some("look_up"), "{news}");
        }
        for not in [
            "Jam berapa sekarang?",
            "Siapa presiden pertama Indonesia?",
            "Buka berita di Kompas",
            "What time is it now?",
            "Sekarang apa?",
            "Kamu lagi apa sekarang?",
        ] {
            assert_eq!(needed(not), None, "{not}");
        }
        assert!(asks_about_screen("What is on my screen?"));
        assert!(!asks_about_screen("Click the video on the screen") && !asks_about_screen("Scroll the screen"));
    }
}
