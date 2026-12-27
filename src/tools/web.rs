//! What Power fetches from the internet itself: a song to play, the weather, facts to answer from.

use std::{sync::Mutex, time::Duration};

use serde_json::{json, Value};

use super::{encode, launch::open};
use crate::{lang, log, memory, reminders};

fn get(url: &str) -> Result<ureq::http::Response<ureq::Body>, String> {
    agent().get(url).header("Accept-Language", lang::pick("en", "id")).call().map_err(|e| e.to_string())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(8))).build().into()
}

/// How much of one currency a unit of another buys: the European Central Bank's reference rate of the last working day.
pub fn rate(from: &str, to: &str) -> Result<f64, String> {
    json(&format!("https://api.frankfurter.dev/v2/providers/ecb/rates?base={from}&quotes={to}"))
        .and_then(|found| found[0]["rate"].as_f64().ok_or("no such rate".into()))
        .map_err(|e| {
            log!("  (exchange rate: {e})");
            lang::pick("I cannot get the exchange rate right now, sir.", "Maaf, Tuan, kursnya sedang tidak bisa saya ambil.").into()
        })
}

/// "Berita hari ini", "what's in the news?". Whole requests: news about something is looked up instead.
pub fn news_wanted(request: &str) -> bool {
    let text = request.to_lowercase().replace(['.', ',', '!', '?'], "").replace("what's", "what is");
    let words: Vec<&str> = text
        .split_whitespace()
        .filter(|w| !matches!(*w, "power" | "tolong" | "coba" | "please" | "me" | "the" | "saya" | "apa" | "dong" | "ada" | "saja"))
        .collect();
    matches!(
        words.join(" ").as_str(),
        "berita"
            | "berita hari ini"
            | "berita terbaru"
            | "berita terkini"
            | "berita terbaru hari ini"
            | "bacakan berita"
            | "bacakan berita hari ini"
            | "bacakan berita terbaru"
            | "news"
            | "news today"
            | "what is news"
            | "what is news today"
            | "what is in news"
            | "what is in news today"
            | "read news"
            | "tell news"
            | "latest news"
            | "headlines"
            | "news headlines"
            | "todays headlines"
            | "today is headlines"
    )
}

/// The first headlines of a news service in the language spoken, with its name: Antara or the BBC.
pub fn news() -> Result<String, String> {
    let (service, feed) = if lang::indonesian() {
        ("Antara", "https://www.antaranews.com/rss/top-news")
    } else {
        ("the BBC", "https://feeds.bbci.co.uk/news/world/rss.xml")
    };
    let page = get(feed).and_then(|mut r| r.body_mut().read_to_string().map_err(|e| e.to_string())).unwrap_or_else(|e| {
        log!("  (news: {e})");
        String::new()
    });
    let titles = headlines(&page);
    if titles.is_empty() {
        return Err(lang::pick("I cannot reach the news right now, sir.", "Maaf, Tuan, beritanya sedang tidak bisa saya ambil.").into());
    }
    Ok(format!("{} {service}: {}.", lang::pick("From", "Dari"), titles.join(". ")))
}

/// The titles of the first four items; before those comes the name of the feed itself.
fn headlines(feed: &str) -> Vec<String> {
    let title = |item: &str| {
        let text = item.split_once("<title>")?.1.split_once("</title>")?.0;
        let text = text.trim().trim_start_matches("<![CDATA[").trim_end_matches("]]>");
        let text = [("&amp;", "&"), ("&quot;", "\""), ("&#039;", "'"), ("&#39;", "'"), ("&apos;", "'")]
            .iter()
            .fold(text.to_string(), |text, (code, sign)| text.replace(code, sign));
        Some(text.trim().trim_end_matches('.').to_string()).filter(|t| !t.is_empty())
    };
    feed.split("<item>").skip(1).filter_map(title).take(4).collect()
}

/// The first video on YouTube's results page: its address and its title.
// shortcut: read off the page, so a new layout of it means the results are shown instead; the official API needs a key.
fn first_video(page: &str) -> Option<(String, String)> {
    let video = &page[page.find(r#""videoRenderer":{"videoId":""#)? + 28..];
    let id = video.get(..11).filter(|id| id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))?;
    let title = video.find(r#""title":{"runs":[{"text":"#).map(|at| &video[at + 25..]);
    let title = title.and_then(|t| serde_json::Deserializer::from_str(t).into_iter::<String>().next()?.ok());
    Some((format!("https://www.youtube.com/watch?v={id}"), title.unwrap_or_default()))
}

/// Two songs at once are noise: whatever plays now, in any app, is paused first.
pub fn pause_all() -> windows::core::Result<()> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
    for session in Manager::RequestAsync()?.join()?.GetSessions()? {
        let _ = session.TryPauseAsync()?.join();
    }
    Ok(())
}

pub fn play(what: &str) -> Result<String, String> {
    if what.is_empty() {
        return Err("no song was named; ask which".into());
    }
    let results = format!("https://www.youtube.com/results?search_query={}", encode(what));
    let page = get(&results).and_then(|mut r| r.body_mut().read_to_string().map_err(|e| e.to_string()));
    let found = page.map_err(|e| log!("  (YouTube: {e})")).ok().and_then(|page| first_video(&page));
    let Some((video, title)) = found else {
        open(&results)?;
        return Ok("Nothing is playing yet: only the search results are open.".into());
    };
    if let Err(e) = pause_all() {
        log!("  (nothing paused: {e})");
    }
    open(&video)?;
    Ok(format!("Playing {title}."))
}

/// What is said when the weather is asked for and no city is known.
fn which_city() -> String {
    lang::pick(
        "For which city, sir? Tell me where you live and I will remember it.",
        "Untuk kota mana, Tuan? Beri tahu saya kota tempat tinggal Tuan, nanti saya ingat.",
    )
    .into()
}

/// "di Bandung", "in New York", "cuaca Medan": the city named in `text`.
pub fn city(text: &str) -> Option<String> {
    const NOT: &[&str] = &[
        "luar", "sini", "sana", "situ", "rumah", "kantor", "hari", "ini", "itu", "besok", "lusa", "nanti", "sekarang", "malam", "pagi",
        "siang", "sore", "minggu", "depan", "akan", "apakah", "apa", "bagaimana", "gimana", "hujan", "cerah", "panas", "dingin", "nggak",
        "gak", "tidak", "ya", "dong", "tuan", "power", "peter", "saat", "the", "a", "my", "today", "tomorrow", "tonight", "now", "right",
        "on", "is", "it", "like", "outside", "here", "this", "next", "week", "weekend", "morning", "evening", "afternoon", "please", "be",
        "will", "going", "rain", "and", "dan", "kota", "city", "of", "bawa", "perlu", "berapa", "for", "at", "in", "di", "ke", "untuk",
        "pada", "forecast", "sir", "senin", "selasa", "rabu", "kamis", "jumat", "sabtu", "monday", "tuesday", "wednesday", "thursday",
        "friday", "saturday", "sunday", "seperti", "turun", "sih", "kah", "lagi", "sedang", "ada", "payung", "suhu", "cuaca", "weather",
        "mana", "where", "sama", "dengan", "with", "bersama", "sejak", "since", "karena", "because", "tapi", "but", "yang", "saya", "i",
        "an", "kos", "kosan", "asrama", "hotel", "apartemen", "apartment", "house", "room",
    ];
    let words: Vec<&str> = text.split_whitespace().collect();
    let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    let after = |lead: &[&str], capital: bool| {
        words.iter().enumerate().filter(|(_, w)| lead.contains(&bare(w).to_lowercase().as_str())).find_map(|(at, _)| {
            let mut name = Vec::new();
            for word in words[at + 1..].iter().skip_while(|w| matches!(bare(w).to_lowercase().as_str(), "kota" | "the" | "city" | "of")) {
                let clean = bare(word);
                if clean.is_empty() || NOT.contains(&clean.to_lowercase().as_str()) || capital && !clean.starts_with(char::is_uppercase) {
                    break;
                }
                name.push(clean);
                if word.ends_with(['.', ',', '?', '!']) || name.len() == 3 {
                    break;
                }
            }
            (!name.is_empty()).then(|| name.join(" "))
        })
    };
    after(&["di", "ke", "in", "for", "at", "untuk", "kota"], false).or_else(|| after(&["cuaca", "weather", "suhu", "hujan"], true))
}

/// Where the owner lives, as they once said, or `POWER_CITY`.
pub fn home() -> Option<String> {
    memory::home().or_else(|| std::env::var("POWER_CITY").ok().filter(|c| !c.trim().is_empty()))
}

/// A plain question about the weather: the arguments of the tool. A small model makes the answer up instead of asking.
pub fn weather_wanted(request: &str) -> Option<Value> {
    let lower = request.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let about = has(&["cuaca", "cuacanya", "hujan", "gerimis", "payung", "weather", "rain", "raining", "umbrella"])
        || has(&["suhu", "temperature", "panas", "dingin", "hot", "cold"]) && (has(&["luar", "outside"]) || city(request).is_some());
    // About something else, or more than a question: those are the model's.
    let other = has(&[
        "ingatkan", "remind", "lagu", "song", "putar", "play", "buka", "open", "cari", "search", "kenapa", "mengapa", "why", "jelaskan",
        "explain", "artinya", "ketik", "type", "klik", "click", "cpu", "gpu", "laptop", "komputer", "computer", "lalu", "terus", "then",
        "kalau", "if", "suka", "love", "cerita", "story", "kemarin", "yesterday",
    ]) || lower.contains("apa itu")
        || lower.contains("what is rain");
    if !about || other {
        return None;
    }
    let days = [
        "senin", "selasa", "rabu", "kamis", "jumat", "sabtu", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday",
    ];
    let day = if has(&["lusa"]) || lower.contains("day after tomorrow") {
        "lusa"
    } else if has(&["besok", "tomorrow"]) {
        "tomorrow"
    } else {
        // "Minggu" is also a week, so it only counts after "hari".
        days.iter().find(|d| words.contains(*d)).copied().unwrap_or(if lower.contains("hari minggu") { "sunday" } else { "" })
    };
    Some(json!({"place": city(request).unwrap_or_default(), "day": day}))
}

/// The World Meteorological Organization's codes, in a few words.
fn sky(code: i64) -> &'static str {
    match code {
        0 => lang::pick("clear", "cerah"),
        1 | 2 => lang::pick("partly cloudy", "cerah berawan"),
        3 => lang::pick("overcast", "mendung"),
        45 | 48 => lang::pick("foggy", "berkabut"),
        51..=57 => lang::pick("drizzling", "gerimis"),
        61 | 80 => lang::pick("light rain", "hujan ringan"),
        63 | 81 => lang::pick("rain", "hujan"),
        65..=67 | 82 => lang::pick("heavy rain", "hujan lebat"),
        71..=77 | 85 | 86 => lang::pick("snow", "bersalju"),
        95.. => lang::pick("thunderstorms", "hujan petir"),
        _ => lang::pick("changeable", "berubah-ubah"),
    }
}

/// Weather by Open-Meteo.com (CC BY 4.0; free without a key for personal use). Said as it is: a small model garbles numbers.
fn json(url: &str) -> Result<Value, String> {
    get(url).and_then(|mut r| r.body_mut().read_json::<Value>().map_err(|e| e.to_string()))
}

/// A city's name and where it is.
fn whereabouts(place: &str, fail: impl Fn(String) -> String) -> Result<(String, f64, f64), String> {
    // The same city is asked for again and again: looked up once, that saves a second.
    static KNOWN: Mutex<Option<(String, Value)>> = Mutex::new(None);
    let known = KNOWN.lock().unwrap().clone().filter(|(name, _)| *name == place).map(|(_, found)| found);
    let found = match known {
        Some(found) => found,
        None => json(&format!("https://geocoding-api.open-meteo.com/v1/search?count=1&language=id&name={}", encode(place)))
            .map_err(fail)?["results"][0]
            .clone(),
    };
    let (Some(latitude), Some(longitude)) = (found["latitude"].as_f64(), found["longitude"].as_f64()) else {
        return Err(if lang::indonesian() {
            format!("Maaf, Tuan, saya tidak menemukan kota {place}.")
        } else {
            format!("I cannot find a city called {place}, sir.")
        });
    };
    *KNOWN.lock().unwrap() = Some((place.to_string(), found.clone()));
    Ok((found["name"].as_str().unwrap_or(place).trim_start_matches("Kota ").to_string(), latitude, longitude))
}

/// The time in a city, with summer time where it has that.
pub fn time_in(place: &str) -> Result<String, String> {
    let fail = |e: String| {
        log!("  (time: {e})");
        lang::pick("I cannot look that up right now, sir.", "Maaf, Tuan, sedang tidak bisa saya periksa.").to_string()
    };
    let (name, latitude, longitude) = whereabouts(place, fail)?;
    let found =
        json(&format!("https://api.open-meteo.com/v1/forecast?latitude={latitude}&longitude={longitude}&timezone=auto&forecast_days=1"))
            .map_err(fail)?;
    let offset = found["utc_offset_seconds"].as_i64().ok_or_else(|| fail("no time zone".into()))?;
    Ok(reminders::time_at(&name, offset))
}

pub fn weather(place: &str, day: &str) -> Result<String, String> {
    let Some(place) = Some(place.to_string()).filter(|p| !p.is_empty()).or_else(home) else { return Err(which_city()) };
    let ahead = reminders::days_ahead(day)?;
    let fail = |e: String| {
        log!("  (weather: {e})");
        lang::pick("I cannot reach the weather service right now, sir.", "Maaf, Tuan, layanan cuacanya sedang tidak bisa saya hubungi.")
            .to_string()
    };
    let (name, latitude, longitude) = whereabouts(&place, fail)?;
    let forecast = json(&format!(
        "https://api.open-meteo.com/v1/forecast?latitude={latitude}&longitude={longitude}&timezone=auto&forecast_days=8\
         &current=temperature_2m,weather_code&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max"
    ))
    .map_err(fail)?;
    report(&forecast, &name, ahead).ok_or_else(|| fail("no forecast for that day".into()))
}

fn report(forecast: &Value, name: &str, ahead: usize) -> Option<String> {
    let daily = |what: &str| forecast["daily"][what][ahead].as_f64().map(|v| v.round() as i64);
    let (low, high) = (daily("temperature_2m_min")?, daily("temperature_2m_max")?);
    let rain = daily("precipitation_probability_max")?;
    let indonesian = lang::indonesian();
    if ahead == 0 {
        let now = &forecast["current"];
        let (degrees, sky) = (now["temperature_2m"].as_f64()?.round() as i64, sky(now["weather_code"].as_i64()?));
        return Some(if indonesian {
            format!("Di {name} sekarang {degrees} derajat dan {sky}, Tuan. Hari ini {low} sampai {high} derajat, peluang hujan {rain}%.")
        } else {
            format!("It is {degrees} degrees in {name}, sir, {sky}. Today {low} to {high} degrees, with a {rain}% chance of rain.")
        });
    }
    let (day, sky) = (reminders::day_name(ahead), sky(daily("weather_code")?));
    Some(if indonesian {
        format!("{day} di {name} {sky}, Tuan, {low} sampai {high} derajat, peluang hujan {rain}%.")
    } else {
        format!("{day} in {name}: {sky}, sir, {low} to {high} degrees, with a {rain}% chance of rain.")
    })
}

/// Facts from the web as text, by Tavily. None without `POWER_SEARCH_KEY`, or when it does not answer.
pub fn search(question: &str) -> Option<String> {
    let key = std::env::var("POWER_SEARCH_KEY").ok().filter(|k| !k.trim().is_empty())?;
    let body = json!({"query": question, "include_answer": true, "max_results": 4});
    let found = agent().post("https://api.tavily.com/search").header("Authorization", format!("Bearer {}", key.trim())).send_json(&body);
    let found = found.and_then(|mut r| r.body_mut().read_json::<Value>()).map_err(|e| log!("  (search: {e})")).ok()?;
    digest(&found)
}

fn digest(found: &Value) -> Option<String> {
    let short = |v: &Value, most: usize| v.as_str().unwrap_or_default().chars().take(most).collect::<String>();
    let mut text = short(&found["answer"], 600);
    for result in found["results"].as_array().into_iter().flatten() {
        text += &format!("\n- {}: {}", short(&result["title"], 100), short(&result["content"], 350));
    }
    (!text.trim().is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headlines_are_read_from_the_feed() {
        let feed = "<channel><title>Antara</title><item> <title>Satu &amp; dua.</title></item><item><title><![CDATA[Three]]></title></item><item></item>";
        assert_eq!(headlines(feed), ["Satu & dua", "Three"]);
        assert!(news_wanted("Apa berita hari ini?") && news_wanted("What's in the news?"));
        assert!(!news_wanted("Berita tentang gempa hari ini") && !news_wanted("Buka berita"));
    }

    #[test]
    fn the_first_video_is_found_on_the_page() {
        let page = r#"{"adSlotRenderer":{}},{"videoRenderer":{"videoId":"RZvs6RYakNs","thumbnail":{},"title":{"runs":[{"text":"Smile \"Live\""}]}}},{"videoRenderer":{"videoId":"aq4y9rKuCpo""#;
        assert_eq!(first_video(page), Some(("https://www.youtube.com/watch?v=RZvs6RYakNs".into(), "Smile \"Live\"".into())));
        // Nothing but a video's own id may become an address.
        assert_eq!(first_video(r#""videoRenderer":{"videoId":"a&list=evil""#), None);
        assert_eq!(first_video("<html>"), None);
    }

    #[test]
    fn a_question_about_the_weather_is_told_apart() {
        for (said, place, day) in [
            ("Cuaca hari ini gimana?", "", ""),
            ("Besok di Bandung hujan nggak?", "Bandung", "tomorrow"),
            ("Perlu bawa payung nggak ke Surabaya lusa?", "Surabaya", "lusa"),
            ("Berapa suhu di Jakarta sekarang?", "Jakarta", ""),
            ("Bagaimana cuaca Medan hari Jumat?", "Medan", "jumat"),
            ("What's the weather in New York tomorrow?", "New York", "tomorrow"),
            ("Is it going to rain today?", "", ""),
            ("Panas nggak di luar?", "", ""),
        ] {
            assert_eq!(weather_wanted(said), Some(json!({"place": place, "day": day})), "{said}");
        }
        for other in [
            "Putar lagu Hujan di Bulan Juni",
            "Kenapa hujan turun?",
            "Kalau besok hujan ingatkan saya bawa payung",
            "Berapa suhu CPU laptop saya?",
            "Aku suka hujan",
            "Jelaskan apa itu cuaca",
            "Kopinya masih panas",
            "What is on my screen?",
        ] {
            assert_eq!(weather_wanted(other), None, "{other}");
        }
        assert_eq!(city("- Tinggal di Bandung"), Some("Bandung".into()));
        assert_eq!(city("- Lives in Yogyakarta, Indonesia"), Some("Yogyakarta".into()));
    }

    #[test]
    fn the_forecast_is_put_in_words() {
        let days = |values: [f64; 2]| json!(values);
        let forecast = json!({"current": {"temperature_2m": 23.6, "weather_code": 3}, "daily": {"weather_code": days([3.0, 63.0]),
            "temperature_2m_min": days([20.6, 21.0]), "temperature_2m_max": days([28.4, 29.0]), "precipitation_probability_max": days([40.0, 85.0])}});
        assert_eq!(
            report(&forecast, "Bandung", 0).unwrap(),
            "It is 24 degrees in Bandung, sir, overcast. Today 21 to 28 degrees, with a 40% chance of rain."
        );
        assert!(report(&forecast, "Bandung", 1).unwrap().contains("in Bandung: rain, sir, 21 to 29 degrees"));
        assert_eq!(report(&forecast, "Bandung", 5), None);
    }

    #[test]
    fn search_results_become_short_text() {
        let found = json!({"answer": "Yes.", "results": [{"title": "A", "content": "b".repeat(900)}]});
        let text = digest(&found).unwrap();
        assert!(text.starts_with("Yes.\n- A: bbb") && text.len() < 400);
        assert_eq!(digest(&json!({"results": []})), None);
    }
}
