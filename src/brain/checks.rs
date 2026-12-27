//! What a request is about, judged by its words: a small model misses some of this.

use serde_json::Value;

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

/// Does `reply` say that an app was closed when no tool ran? A tab is not an app.
pub fn claims_close(exchange: &[Value], reply: &str) -> bool {
    let (request, reply) = (exchange[0]["content"].as_str().unwrap_or_default().to_lowercase(), reply.to_lowercase());
    let has = |text: &str, list: &[&str]| text.split(|c: char| !c.is_alphanumeric()).any(|w| list.contains(&w));
    !exchange.iter().any(|m| m["role"] == "tool")
        && has(&request, &["close", "quit", "exit", "tutup"])
        && !has(&request, &["tab", "tabs", "tabnya"])
        && has(&reply, &["closed", "ditutup", "tertutup", "tutup"])
        && !reply.trim_end().ends_with('?')
}

/// The last request may ask for two things.
pub fn has_more(history: &[Value]) -> bool {
    let request = history.iter().rfind(|m| m["role"] == "user").and_then(|m| m["content"].as_str()).unwrap_or_default().to_lowercase();
    [" and ", " then ", " dan ", " lalu ", " terus ", " kemudian "].iter().any(|w| request.contains(w))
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
    } else {
        None
    }
}

/// A question about what is on the screen, with nothing to be done there.
pub fn asks_about_screen(request: &str) -> bool {
    let lower = request.to_lowercase();
    let acts = [
        "click", "open", "scroll", "type", "close", "press", "search", "play", "remind", "klik", "buka", "gulir", "ketik", "tutup",
        "tekan", "cari", "putar", "ingatkan",
    ];
    needed(request) == Some("look") && !lower.split(|c: char| !c.is_alphanumeric()).any(|w| acts.contains(&w))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_unclosed_app_is_noticed() {
        let asked = |text: &str| json!({"role": "user", "content": text});
        assert!(claims_close(&[asked("Close calculator.")], "Closed the Calculator."));
        assert!(!claims_close(&[asked("Close this tab.")], "Closed the tab."));
        assert!(!claims_close(&[asked("Close Chrome."), json!({"role": "tool", "content": "Closed chrome."})], "Closed."));
        assert!(!claims_close(&[asked("Is the shop closed?")], "It is closed today."));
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
        assert!(asks_about_screen("What is on my screen?"));
        assert!(!asks_about_screen("Click the video on the screen") && !asks_about_screen("Scroll the screen"));
    }
}
