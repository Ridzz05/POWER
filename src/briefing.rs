//! The day at a glance: the date, the weather, what is set for today and what is on the to-do list. Put together here and said
//! as it is, since a small model garbles times and numbers.

use crate::{lang, lists, reminders, tools};

/// "Ringkasan pagi", "apa agenda hari ini?", "brief me". Whole requests only: "ringkasan rapat hari ini" is about something else.
pub fn wanted(request: &str) -> bool {
    let text = request.to_lowercase().replace([',', '.', '!', '?', '\''], "");
    let mut words: Vec<&str> = text.split_whitespace().collect();
    words.retain(|w| !matches!(*w, "power" | "tolong" | "coba" | "please" | "saya" | "aku" | "my" | "me" | "the" | "dong" | "ya"));
    matches!(
        words.join(" ").as_str(),
        "ringkasan pagi"
            | "ringkasan hari ini"
            | "berikan ringkasan pagi"
            | "berikan ringkasan hari ini"
            | "bacakan ringkasan hari ini"
            | "laporan pagi"
            | "agenda hari ini"
            | "apa agenda hari ini"
            | "apa saja agenda hari ini"
            | "ada agenda apa hari ini"
            | "ada apa hari ini"
            | "jadwal hari ini"
            | "apa jadwal hari ini"
            | "apa saja jadwal hari ini"
            | "brief"
            | "briefing"
            | "morning briefing"
            | "morning summary"
            | "daily briefing"
            | "give morning briefing"
            | "give morning summary"
            | "give a briefing"
            | "whats on today"
            | "what is on today"
            | "whats on agenda today"
            | "what is on agenda today"
            | "whats agenda today"
            | "how does day look"
    )
}

pub fn today() -> String {
    let mut parts = vec![reminders::date()];
    // Without a known city, or without the internet, the rest is still worth hearing.
    if tools::knows_home() {
        parts.push(tools::weather_today().unwrap_or_else(|why| why));
    }
    parts.push(reminders::today().unwrap_or_else(|why| why));
    let tasks = lists::things("tugas");
    if !tasks.is_empty() {
        parts.push(format!("{}: {}.", lang::pick("To do", "Daftar tugas"), tasks.join(", ")));
    }
    if let Some((percent, false)) = reminders::battery().filter(|(percent, _)| *percent <= 30) {
        parts.push(if lang::indonesian() { format!("Baterai tinggal {percent}%.") } else { format!("The battery is at {percent}%.") });
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::wanted;

    #[test]
    fn only_a_whole_request_is_the_briefing() {
        for said in [
            "Ringkasan pagi",
            "Apa agenda hari ini?",
            "Tolong berikan ringkasan hari ini, Power.",
            "What's on my agenda today?",
            "Brief me",
        ] {
            assert!(wanted(said), "{said}");
        }
        for said in ["Selamat pagi", "Ringkasan rapat hari ini", "Apa jadwal kereta hari ini?", "Ingatkan agenda hari ini jam 5"] {
            assert!(!wanted(said), "{said}");
        }
    }
}
