//! What Power says without being asked: reminders and timers, kept in `reminders.json`, and a low battery.
// Times are local clock time: "at seven" is seven on the clock wherever the owner is. A timer counts minutes instead, so it
// also keeps how far the clock was from UTC, and moves with it.

use std::sync::Mutex;

#[cfg(unix)]
use crate::wintime::{FileTimeToSystemTime, GetSystemTime, SystemTimeToFileTime, FILETIME, SYSTEMTIME};
use serde_json::{json, Value};
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::{
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        SystemInformation::GetSystemTime,
        Time::{FileTimeToSystemTime, SystemTimeToFileTime},
    },
};

use crate::{config, lang, log, pick, text::words};

const DAY: i64 = 24 * 60 * 60;
const WEEKDAYS: [(&str, &str); 7] = [
    ("sunday", "Minggu"),
    ("monday", "Senin"),
    ("tuesday", "Selasa"),
    ("wednesday", "Rabu"),
    ("thursday", "Kamis"),
    ("friday", "Jumat"),
    ("saturday", "Sabtu"),
];
const MONTHS: [(&str, &str); 12] = [
    ("January", "Januari"),
    ("February", "Februari"),
    ("March", "Maret"),
    ("April", "April"),
    ("May", "Mei"),
    ("June", "Juni"),
    ("July", "Juli"),
    ("August", "Agustus"),
    ("September", "September"),
    ("October", "Oktober"),
    ("November", "November"),
    ("December", "Desember"),
];
/// Later than this, say when it was meant for: the PC was off or asleep.
const LATE: i64 = 2 * 60;

/// Seconds on the local clock. None for a date that does not exist.
fn seconds(t: &SYSTEMTIME) -> Option<i64> {
    let mut file = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let ok = unsafe { SystemTimeToFileTime(t, &mut file) } != 0;
    ok.then_some(((file.dwHighDateTime as i64) << 32 | file.dwLowDateTime as i64) / 10_000_000)
}

fn clock(seconds: i64) -> SYSTEMTIME {
    let ticks = seconds * 10_000_000;
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    unsafe {
        let mut t = std::mem::zeroed();
        FileTimeToSystemTime(&file, &mut t);
        t
    }
}

fn now() -> i64 {
    seconds(&log::now()).unwrap_or_default()
}

/// How far the clock is ahead of UTC, in seconds: whole quarters of an hour, everywhere.
fn ahead_of_utc() -> i64 {
    let utc = unsafe {
        let mut t = std::mem::zeroed();
        GetSystemTime(&mut t);
        t
    };
    let ahead = now() - seconds(&utc).unwrap_or_default();
    (ahead + 450).div_euclid(900) * 900
}

/// Timers set before the clock changed its zone, or to or from summer time, moved along with it.
fn keep_length(all: &mut [Value], ahead: i64) {
    for timer in all {
        if let (Some(at), Some(was)) = (timer["at"].as_i64(), timer["ahead_of_utc"].as_i64()) {
            timer["at"] = json!(at + ahead - was);
            timer["ahead_of_utc"] = json!(ahead);
        }
    }
}

/// An error for a file that cannot be understood, so that it is not overwritten.
fn read() -> Result<Vec<Value>, String> {
    match std::fs::read_to_string(config::root().join("reminders.json")) {
        Ok(text) => {
            let mut all: Vec<Value> = serde_json::from_str(&text).map_err(|e| format!("reminders.json is damaged: {e}"))?;
            keep_length(&mut all, ahead_of_utc());
            Ok(all)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("reminders.json cannot be read: {e}")),
    }
}

fn write(all: &[Value]) -> Result<(), String> {
    config::save("reminders.json", &format!("{:#}\n", json!(all))).map_err(|e| format!("reminders not saved: {e}"))
}

/// "friday", "jumat" or "hari Jumat".
fn weekday(name: &str) -> Option<usize> {
    let name = name.trim_start_matches("hari ");
    WEEKDAYS.iter().position(|d| d.0 == name || d.1.to_lowercase() == name)
}

/// A small model writes numbers as text now and then.
fn minutes(args: &Value) -> Option<f64> {
    args["in_minutes"].as_f64().or_else(|| args["in_minutes"].as_str()?.trim().parse().ok()).filter(|m| *m > 0.0)
}

/// When `args` ask for: `in_minutes`, or `time` with an optional `day`.
fn when(args: &Value, now: i64) -> Result<i64, String> {
    if let Some(minutes) = minutes(args) {
        return Ok(now + (minutes * 60.0).round() as i64);
    }
    let time = args["time"].as_str().unwrap_or_default().trim();
    // Some models put the date in here too.
    let (date, time) = time.split_once([' ', 'T']).unwrap_or(("", time));
    let (hour, minute) = time
        .split_once([':', '.'])
        .ok_or("no time was given. If the owner stated a fact to remember, that is already done: just say so. Otherwise ask when")?;
    let number = |s: &str, most: i64| s.parse::<i64>().ok().filter(|n| (0..=most).contains(n)).ok_or(format!("{time} is not a time"));
    let of_day = number(hour, 23)? * 3600 + number(minute, 59)? * 60;
    let today = now - now % DAY;
    let day = args["day"].as_str().unwrap_or(date).trim().to_lowercase();
    let at = of_day
        + match day.as_str() {
            "" => today + if today + of_day <= now { DAY } else { 0 },
            "today" | "hari ini" => today,
            "tomorrow" | "besok" => today + DAY,
            "day after tomorrow" | "lusa" => today + 2 * DAY,
            // The next one: a week from now when it is today and the time has passed.
            name if weekday(name).is_some() => {
                let wanted = weekday(name).unwrap_or_default() as i64;
                let ahead = (wanted - clock(now).wDayOfWeek as i64).rem_euclid(7);
                today + DAY * if ahead == 0 && today + of_day <= now { 7 } else { ahead }
            }
            date => {
                let parts: Vec<u16> = date.split('-').filter_map(|p| p.parse().ok()).collect();
                let [year, month, day] = parts[..] else { return Err(format!("{date} is not a date; use YYYY-MM-DD")) };
                let start =
                    |year| seconds(&SYSTEMTIME { wYear: year, wMonth: month, wDay: day, ..clock(0) }).ok_or(format!("there is no {date}"));
                // Late in the year a small model gives "3 January" the year that is ending.
                match start(year)? {
                    long_past if long_past < now - 30 * DAY => start(clock(now).wYear + 1)?,
                    start => start,
                }
            }
        };
    if at <= now {
        Err("that time has already passed".into())
    } else {
        Ok(at)
    }
}

/// How many days from now `day` is, as the forecast counts: 0 to 7.
pub fn days_ahead(day: &str) -> Result<usize, String> {
    let day = day.trim().to_lowercase();
    if matches!(day.as_str(), "" | "now" | "today" | "sekarang" | "hari ini") {
        return Ok(0);
    }
    let now = now();
    let ahead = when(&json!({"time": "23:59", "day": day}), now)? / DAY - now / DAY;
    usize::try_from(ahead).ok().filter(|d| *d <= 7).ok_or("the forecast reaches seven days ahead".into())
}

/// That day's name at the start of a sentence: "Besok", "Friday".
pub fn day_name(ahead: usize) -> String {
    let weekday = WEEKDAYS[(clock(now()).wDayOfWeek as usize + ahead) % 7];
    match ahead {
        1 => lang::pick("Tomorrow", "Besok").into(),
        2 if lang::indonesian() => "Lusa".into(),
        _ if lang::indonesian() => format!("Hari {}", weekday.1),
        _ => format!("{}{}", weekday.0[..1].to_uppercase(), &weekday.0[1..]),
    }
}

/// "in 10 minutes", "at 19:00", "tomorrow at 07:00", as it is said.
fn moment(at: i64, now: i64) -> String {
    let t = clock(at);
    let time = format!("{:02}:{:02}", t.wHour, t.wMinute);
    let (days, month) = (at / DAY - now / DAY, MONTHS[(t.wMonth as usize + 11) % 12]);
    let weekday = WEEKDAYS[t.wDayOfWeek as usize % 7];
    if lang::indonesian() {
        match days {
            _ if at - now < 60 => format!("{} detik lagi", at - now),
            _ if at - now < 3600 => format!("{} menit lagi", (at - now + 30) / 60),
            0 => format!("jam {time}"),
            1 => format!("besok jam {time}"),
            2..=6 => format!("hari {} jam {time}", weekday.1),
            _ => format!("tanggal {} {} jam {time}", t.wDay, month.1),
        }
    } else {
        match days {
            _ if at - now < 60 => format!("in {} seconds", at - now),
            _ if at - now < 120 => "in 1 minute".into(),
            _ if at - now < 3600 => format!("in {} minutes", (at - now + 30) / 60),
            0 => format!("at {time}"),
            1 => format!("tomorrow at {time}"),
            2..=6 => format!("on {}{} at {time}", weekday.0[..1].to_uppercase(), &weekday.0[1..]),
            _ => format!("on {} {} at {time}", month.0, t.wDay),
        }
    }
}

/// Hold the model to the day the owner named: a small one makes up "tomorrow", or takes "lusa" for it.
/// `before` is what the owner said last, where the day may have been given.
pub fn correct_day(args: &mut Value, request: &str, before: &str) {
    let names = |text: &str, days: &[&str]| words(&text.to_lowercase()).iter().any(|w| days.contains(w));
    let some_day = |text: &str| {
        let months = MONTHS.iter().chain(&WEEKDAYS).any(|(en, id)| names(text, &[&en.to_lowercase(), &id.to_lowercase()]));
        months
            || names(
                text,
                &["besok", "lusa", "tomorrow", "tanggal", "hari", "minggu", "bulan", "days", "week", "month", "date", "st", "th"],
            )
    };
    if names(request, &["lusa"]) || request.to_lowercase().contains("day after tomorrow") {
        args["day"] = json!("lusa");
    } else if names(request, &["besok", "tomorrow"]) {
        args["day"] = json!("tomorrow");
    } else if !some_day(request) && !some_day(before) && args["time"].as_str().is_some_and(|t| t.len() <= 5) {
        args["day"] = json!("");
    }
}

/// "Setiap hari", "every Monday": how often, by the owner's own words, as a small model leaves it out or makes it a date.
/// Err for a rhythm that is not kept.
pub fn correct_repeat(args: &mut Value, request: &str) -> Result<(), String> {
    let request = request.to_lowercase();
    let words = words(&request);
    let next = words.iter().position(|w| matches!(*w, "setiap" | "tiap" | "every" | "each")).map(|at| &words[at + 1..]);
    let (repeat, day) = match next {
        _ if words.contains(&"daily") => ("day", ""),
        None => return Ok(()),
        Some(["hari", "kerja", ..] | ["weekday" | "workday", ..]) => ("workday", ""),
        Some(["hari", name, ..] | [name, ..]) if weekday(name).is_some() => ("week", *name),
        Some(["hari" | "day" | "pagi" | "siang" | "sore" | "malam" | "morning" | "afternoon" | "evening" | "night", ..]) => ("day", ""),
        _ => return Err("reminders can only repeat every day, every workday or every week on a named day. Say so".into()),
    };
    args["repeat"] = json!(repeat);
    args["day"] = json!(day);
    Ok(())
}

/// The next time after `now` for a reminder first meant for `at`.
fn again(at: i64, repeat: &str, now: i64) -> i64 {
    let step = if repeat == "week" { 7 * DAY } else { DAY };
    let mut next = at;
    while next <= now || repeat == "workday" && matches!(clock(next).wDayOfWeek, 0 | 6) {
        next += step;
    }
    next
}

/// "every day at 07:00".
fn rhythm(at: i64, repeat: &str) -> String {
    let t = clock(at);
    let name = WEEKDAYS[t.wDayOfWeek as usize % 7];
    let (often, at) = match repeat {
        "week" => (lang::pick(name.0, name.1), lang::pick("at", "jam")),
        "workday" => (lang::pick("workday", "hari kerja"), lang::pick("at", "jam")),
        _ => (lang::pick("day", "hari"), lang::pick("at", "jam")),
    };
    format!("{} {often} {at} {:02}:{:02}", lang::pick("every", "setiap"), t.wHour, t.wMinute)
}

fn describe(reminder: &Value) -> String {
    let text = reminder["text"].as_str().filter(|t| !t.is_empty()).unwrap_or("timer");
    let at = reminder["at"].as_i64().unwrap_or_default();
    format!("{text}, {}", reminder["repeat"].as_str().map_or_else(|| moment(at, now()), |repeat| rhythm(at, repeat)))
}

// The answers below are said as they are: a small model garbles times when it repeats them.

pub fn set(args: &Value) -> Result<String, String> {
    let now = now();
    let repeat = args["repeat"].as_str();
    let at = when(args, now)?;
    let at = repeat.map_or(at, |repeat| again(at, repeat, now));
    let text = args["text"].as_str().unwrap_or_default().trim().trim_end_matches('.');
    // "timer" is no more than the lack of a text.
    let text = if text.to_lowercase().starts_with("timer") { "" } else { text };
    let mut all = read()?;
    let mut new = json!({"at": at, "text": text, "indonesian": lang::indonesian()});
    if minutes(args).is_some() {
        new["ahead_of_utc"] = json!(ahead_of_utc());
    }
    if let Some(repeat) = repeat {
        new["repeat"] = json!(repeat);
    }
    all.push(new);
    write(&all)?;
    let moment = repeat.map_or_else(|| moment(at, now), |repeat| rhythm(at, repeat));
    Ok(match (lang::indonesian(), text) {
        (true, "") => format!("Baik, Tuan. Timernya selesai {moment}."),
        (true, _) => format!("Baik, Tuan. Saya ingatkan {moment}: {text}."),
        (false, "") => format!("Very good, sir. The timer ends {moment}."),
        (false, _) => format!("Very good, sir. I will remind you {moment}: {text}."),
    })
}

pub fn list() -> Result<String, String> {
    let mut all = read()?;
    all.sort_by_key(|r| r["at"].as_i64());
    let each = all.iter().map(describe).collect::<Vec<_>>().join("; ");
    Ok(match all.len() {
        0 => lang::pick("Nothing is set, sir.", "Belum ada pengingat, Tuan.").into(),
        n if lang::indonesian() => format!("Ada {n} pengingat, Tuan: {each}."),
        1 => format!("There is one, sir: {each}."),
        n => format!("There are {n}, sir: {each}."),
    })
}

/// "Apa saja pengingat saya?", "how long is left on the timer?": whether only the timers are asked about. Whole requests only.
fn list_wanted(request: &str) -> Option<bool> {
    let text = request.to_lowercase().replace(['.', ',', '!', '?'], " ");
    let idle = ["power", "peter", "tolong", "coba", "please", "my", "the", "me", "saya", "itu", "dong", "ya", "sekarang", "now"];
    let words = text.split_whitespace().map(|w| w.strip_suffix("nya").or_else(|| w.strip_suffix("ku")).unwrap_or(w));
    match words.filter(|w| !idle.contains(w)).collect::<Vec<_>>().join(" ").as_str() {
        "berapa lama lagi timer"
        | "timer berapa lama lagi"
        | "timer tinggal berapa lama"
        | "timer tinggal berapa menit"
        | "berapa sisa timer"
        | "sisa timer"
        | "sisa timer berapa"
        | "berapa sisa waktu timer"
        | "how long is left on timer"
        | "how much time is left on timer"
        | "how much longer on timer" => Some(true),
        "apa saja pengingat"
        | "apa pengingat"
        | "pengingat apa saja"
        | "ada pengingat apa saja"
        | "daftar pengingat"
        | "sebutkan pengingat"
        | "bacakan pengingat"
        | "cek pengingat"
        | "what are reminders"
        | "what reminders do i have"
        | "what reminders are set"
        | "do i have any reminders"
        | "list reminders"
        | "read reminders"
        | "show reminders"
        | "check reminders" => Some(false),
        _ => None,
    }
}

/// Said at once: a small model garbles times when it repeats them.
pub fn asked(request: &str) -> Option<String> {
    Some(if list_wanted(request)? { timers() } else { list() }.unwrap_or_else(|why| why))
}

fn timers() -> Result<String, String> {
    let (all, now) = (read()?, now());
    let mut ends: Vec<i64> = all.iter().filter(|r| r["text"] == "").filter_map(|r| r["at"].as_i64()).filter(|at| *at > now).collect();
    ends.sort_unstable();
    let each = ends.iter().map(|at| moment(*at, now)).collect::<Vec<_>>().join(lang::pick(" and ", " dan "));
    Ok(match (each.as_str(), lang::indonesian()) {
        ("", _) => lang::pick("No timer is running, sir.", "Tidak ada timer yang berjalan, Tuan.").into(),
        (_, true) => format!("Timernya selesai {each}, Tuan."),
        (_, false) => format!("The timer ends {each}, sir."),
    })
}

/// "It is 14:05."
pub fn time() -> String {
    let t = clock(now());
    format!("{} {:02}:{:02}{}", lang::pick("It is", "Sekarang jam"), t.wHour, t.wMinute, lang::pick(", sir.", ", Tuan."))
}

/// The time where the clock is `offset` seconds ahead of UTC, and the day when that is another one there.
pub fn time_at(place: &str, offset: i64) -> String {
    let (here, there) = (now(), now() - ahead_of_utc() + offset);
    let t = clock(there);
    let day = match (there.div_euclid(DAY) - here.div_euclid(DAY), lang::indonesian()) {
        (0, _) => "",
        (1.., true) => " besok",
        (1.., false) => " tomorrow",
        (_, true) => " kemarin",
        (_, false) => " yesterday",
    };
    if lang::indonesian() {
        format!("Di {place} sekarang jam {:02}:{:02}{day}, Tuan.", t.wHour, t.wMinute)
    } else {
        format!("In {place} it is {:02}:{:02}{day}, sir.", t.wHour, t.wMinute)
    }
}

/// Today's date, as it is said: "Senin, 28 Desember."
pub fn date() -> String {
    date_in(0)
}

/// The date so many days from now: "Besok Rabu, 30 Desember."
pub fn date_in(days: i64) -> String {
    let t = clock(now() + days * DAY);
    let (weekday, month) = (WEEKDAYS[t.wDayOfWeek as usize % 7], MONTHS[(t.wMonth as usize + 11) % 12]);
    let lead = match (days, lang::indonesian()) {
        (0, id) => if id { "Hari ini" } else { "It is" }.into(),
        (1, id) => if id { "Besok" } else { "Tomorrow is" }.into(),
        (-1, id) => if id { "Kemarin" } else { "Yesterday was" }.into(),
        (_, true) => format!("{days} hari lagi"),
        (_, false) => format!("In {days} days it is"),
    };
    if lang::indonesian() {
        format!("{lead} {}, {} {}.", weekday.1, t.wDay, month.1)
    } else {
        format!("{lead} {}{}, {} {}.", weekday.0[..1].to_uppercase(), &weekday.0[1..], month.0, t.wDay)
    }
}

/// "Berapa hari lagi Natal?", "how many days until 17 August?", "until Friday": how many. Whole requests only.
fn days_until(request: &str, now: i64) -> Option<i64> {
    let text = request.to_lowercase().replace(['.', ',', '?', '!'], " ");
    let text = text.split_whitespace().filter(|w| !matches!(*w, "power" | "peter" | "tolong" | "the")).collect::<Vec<_>>().join(" ");
    let leads = [
        "berapa hari lagi ",
        "berapa hari sampai ",
        "berapa hari menuju ",
        "how many days until ",
        "how many days till ",
        "how many days to ",
        "how many days are there until ",
        "how many days left until ",
    ];
    let rest = leads.iter().find_map(|lead| text.strip_prefix(lead))?;
    let words: Vec<&str> = rest.split(' ').filter(|w| !matches!(*w, "sampai" | "menuju" | "ke" | "hari" | "tanggal" | "of")).collect();
    let month = |name: &str| MONTHS.iter().position(|m| m.0.to_lowercase() == name || m.1.to_lowercase() == name).map(|m| m as u16 + 1);
    let day = |word: &str| word.trim_end_matches(char::is_alphabetic).parse::<u16>().ok();
    let (day, month) = match words[..] {
        ["natal" | "christmas"] => (25, 12),
        ["tahun", "baru"] | ["new", "year" | "years" | "year's"] => (1, 1),
        [name] => {
            let ahead = (weekday(name)? as i64 - clock(now).wDayOfWeek as i64).rem_euclid(7);
            return Some(if ahead == 0 { 7 } else { ahead });
        }
        [a, b] => month(b).and_then(|m| Some((day(a)?, m))).or_else(|| month(a).and_then(|m| Some((day(b)?, m))))?,
        _ => return None,
    };
    let (today, year) = (now / DAY, clock(now).wYear);
    // Up to eight years on, as 29 February can be that far away.
    let days = (year..=year + 8).filter_map(|y| seconds(&SYSTEMTIME { wYear: y, wMonth: month, wDay: day, ..clock(0) }));
    days.map(|at| at / DAY - today).find(|ahead| *ahead >= 0)
}

pub fn until(request: &str) -> Option<String> {
    Some(match (days_until(request, now())?, lang::indonesian()) {
        (0, id) => if id { "Hari ini juga, Tuan." } else { "That is today, sir." }.into(),
        (1, id) => if id { "Besok, Tuan." } else { "Tomorrow, sir." }.into(),
        (days, true) => format!("{days} hari lagi, Tuan."),
        (days, false) => format!("In {days} days, sir."),
    })
}

/// What is still to come before midnight.
pub fn today() -> Result<String, String> {
    let now = now();
    let mut all = read()?;
    all.retain(|r| r["at"].as_i64().is_some_and(|at| at >= now && at / DAY == now / DAY));
    all.sort_by_key(|r| r["at"].as_i64());
    if all.is_empty() {
        return Ok(lang::pick("Nothing is set for today, sir.", "Tidak ada pengingat untuk hari ini, Tuan.").into());
    }
    let each = all.iter().map(|r| {
        let t = clock(r["at"].as_i64().unwrap_or_default());
        let text = r["text"].as_str().filter(|t| !t.is_empty()).unwrap_or("timer");
        format!("{:02}:{:02} {text}", t.wHour, t.wMinute)
    });
    Ok(format!("{}: {}.", lang::pick("Today", "Pengingat hari ini"), each.collect::<Vec<_>>().join("; ")))
}

/// The time of day in "19:00", "7 am", "the 19" or "wake up at 7.30", and whether nothing else was said.
fn clock_named(which: &str) -> Option<(u16, u16, bool)> {
    let spaced = which.replace("a.m.", "am").replace("p.m.", "pm");
    let mut words: Vec<&str> = spaced.split_whitespace().collect();
    words.retain(|w| !matches!(*w, "at" | "the" | "one" | "jam" | "pukul" | "yang" | "o'clock"));
    let half = |w: &str| matches!(w, "am" | "pm" | "pagi" | "siang" | "sore" | "malam");
    let (mut time, mut part, mut rest) = (None, "", 0);
    for word in &words {
        let digits = word.trim_end_matches(char::is_alphabetic);
        let number = |s: &str, most: u16| s.parse::<u16>().ok().filter(|n| *n <= most);
        let read = match digits.split_once([':', '.']) {
            Some((hour, minute)) if minute.len() == 2 => number(hour, 23).zip(number(minute, 59)),
            None => number(digits, 23).map(|hour| (hour, 0)),
            _ => None,
        };
        let end = &word[digits.len()..];
        match read {
            Some(read) if time.is_none() && (end.is_empty() || half(end)) => {
                // A bare number among other words is more likely an amount.
                if digits.contains([':', '.']) || !end.is_empty() || words.iter().all(|w| w == word || half(w)) {
                    (time, part) = (Some(read), if end.is_empty() { part } else { end });
                } else {
                    rest += 1;
                }
            }
            _ if half(word) => part = word,
            _ => rest += 1,
        }
    }
    let (hour, minute) = time?;
    let hour = match part {
        "am" | "pagi" if hour == 12 => 0,
        "pm" | "sore" if hour < 12 => hour + 12,
        "malam" if (5..12).contains(&hour) => hour + 12,
        "siang" if hour < 5 => hour + 12,
        _ => hour,
    };
    Some((hour, minute, rest == 0))
}

/// Which of the reminders are meant, or an error naming them when it could be one of several.
fn chosen(all: &[Value], which: &str) -> Result<Vec<bool>, Vec<String>> {
    let which = which.trim().to_lowercase();
    let name = ["all", "semua"].iter().find_map(|w| which.strip_prefix(w)).filter(|rest| rest.is_empty() || rest.starts_with(' '));
    let (every, which) = (name.is_some(), name.unwrap_or(&which).trim());
    let which = if every && matches!(which, "reminders" | "of them" | "pengingat") { "" } else { which };
    let time = clock_named(which);
    let at = |r: &Value| r["at"].as_i64().unwrap_or_default();
    let at_time = |r: &Value| {
        let t = clock(at(r));
        time.is_some_and(|(hour, minute, _)| (t.wHour, t.wMinute) == (hour, minute))
    };
    let named = |r: &Value| {
        let timer = r["text"].as_str().unwrap_or_default().is_empty() && which.contains("timer");
        !which.is_empty() && (timer || describe(r).to_lowercase().contains(which))
    };
    // "7:00" is also in "17:00", so a time alone is compared as a time.
    let only_time = time.is_some_and(|(.., only)| only);
    let mut meant: Vec<bool> = all.iter().map(|r| every && which.is_empty() || if only_time { at_time(r) } else { named(r) }).collect();
    if !meant.contains(&true) {
        meant = all.iter().map(at_time).collect();
    }
    let mut found: Vec<&Value> = all.iter().zip(&meant).filter(|(_, m)| **m).map(|(r, _)| r).collect();
    found.sort_by_key(|r| at(r));
    // The same one set twice is one reminder to the owner.
    if !every && found.windows(2).any(|two| at(two[0]) != at(two[1])) {
        let clocked = |r: &&Value| {
            let (t, said) = (clock(at(r)), describe(r));
            let time = format!("{:02}:{:02}", t.wHour, t.wMinute);
            if said.contains(&time) {
                said
            } else {
                format!("{said} ({time})")
            }
        };
        return Err(found.iter().map(clocked).collect());
    }
    Ok(meant)
}

pub fn cancel(which: &str) -> Result<String, String> {
    let all = read()?;
    let meant = chosen(&all, which).map_err(|several| {
        let several = several.join("; ");
        if lang::indonesian() {
            format!("ada beberapa: {several}. Belum ada yang dibatalkan. Pakai jam yang dimaksud, atau tanyakan yang mana.")
        } else {
            format!("several fit: {several}. None is cancelled yet. Use the time of the one meant, or ask the owner which.")
        }
    })?;
    let mut keep = meant.iter().map(|m| !m);
    let (kept, gone): (Vec<Value>, Vec<Value>) = all.into_iter().partition(|_| keep.next().unwrap_or(true));
    if gone.is_empty() {
        let set = list()?;
        return Err(pick!("nothing is called {which}. {set}", "Tidak ada pengingat {which}. {set}"));
    }
    write(&kept)?;
    let gone = gone.iter().map(describe).collect::<Vec<_>>().join("; ");
    Ok(pick!("Cancelled, sir: {gone}.", "Sudah saya batalkan, Tuan: {gone}."))
}

/// The text of the reminder said last, or of all that were said together, for "remind me again in ten minutes".
static LAST: Mutex<Option<String>> = Mutex::new(None);

/// "Tunda 10 menit", "snooze", "remind me again in 5 minutes": how many minutes, ten when that is not said.
fn snooze_wanted(request: &str) -> Option<f64> {
    let text = request.to_lowercase();
    let polite = ["", "power", "tolong", "please", "dong", "ya", "dulu"];
    let words = text.split_whitespace().map(|w| w.trim_matches(['.', ',', '!', '?'])).filter(|w| !polite.contains(w));
    let words: Vec<&str> = words.collect();
    let leads = [
        &["tunda"][..],
        &["snooze"],
        &["nanti", "ingatkan", "lagi"],
        &["ingatkan", "lagi"],
        &["ingatkan", "saya", "lagi"],
        &["remind", "me", "again"],
        &["ingetin", "lagi"],
    ];
    let rest = leads.iter().find_map(|lead| words.strip_prefix(*lead))?;
    let (minutes, rest) = crate::tools::answers::duration(rest)?;
    // About something else: "tunda rapat besok".
    let known =
        ["lagi", "it", "in", "for", "dalam", "pengingatnya", "pengingat", "alarmnya", "sebentar", "later", "selama", "itu", "again"];
    rest.iter().all(|word| known.contains(word)).then(|| minutes.unwrap_or(10.0))
}

/// Set the reminder said last once more.
pub fn snooze(request: &str) -> Option<String> {
    let minutes = snooze_wanted(request)?;
    // Without one, "ingatkan lagi" is the model's to understand.
    let text = LAST.lock().unwrap().clone()?;
    Some(set(&json!({"in_minutes": minutes, "text": text})).unwrap_or_else(|why| why))
}

/// What to say for the reminders whose time has come, and whether in Indonesian; they are then forgotten.
pub fn due() -> Vec<(String, bool)> {
    let now = now();
    let (due, mut waiting): (Vec<Value>, Vec<Value>) =
        read().unwrap_or_default().into_iter().partition(|r| r["at"].as_i64().is_some_and(|at| at <= now));
    if due.is_empty() {
        return Vec::new();
    }
    for reminder in &due {
        if let (Some(at), Some(repeat)) = (reminder["at"].as_i64(), reminder["repeat"].as_str()) {
            let mut next = reminder.clone();
            next["at"] = json!(again(at, repeat, now));
            waiting.push(next);
        }
    }
    // Kept, it would be said again every second.
    if let Err(e) = write(&waiting) {
        log!("error: {e}");
    }
    let texts: Vec<&str> = due.iter().filter_map(|r| r["text"].as_str()).filter(|text| !text.is_empty()).collect();
    *LAST.lock().unwrap() = Some(texts.join(lang::pick(" and ", " dan ")));
    // Spoken in the language it was asked in.
    due.iter().map(|r| (announce(r, now), r["indonesian"] == true)).collect()
}

fn announce(reminder: &Value, now: i64) -> String {
    let indonesian = reminder["indonesian"] == true;
    let at = reminder["at"].as_i64().unwrap_or_default();
    let (t, text) = (clock(at), reminder["text"].as_str().unwrap_or_default());
    let missed = now - at > LATE;
    match (indonesian, missed, text) {
        (true, false, "") => "Waktunya habis, Tuan.".into(),
        (true, false, _) => format!("Tuan, saya ingatkan: {text}."),
        (true, true, "") => format!("Tuan, timer jam {:02}:{:02} sudah lewat.", t.wHour, t.wMinute),
        (true, true, _) => format!("Tuan, ada pengingat jam {:02}:{:02} yang terlewat: {text}.", t.wHour, t.wMinute),
        (false, false, "") => "Time is up, sir.".into(),
        (false, false, _) => format!("A reminder, sir: {text}."),
        (false, true, "") => format!("Your timer went off at {:02}:{:02}, sir.", t.wHour, t.wMinute),
        (false, true, _) => format!("You missed a reminder at {:02}:{:02}, sir: {text}.", t.wHour, t.wMinute),
    }
}

/// Percent left, and whether the PC is plugged in. None without a battery.
#[cfg(unix)]
pub fn battery() -> Option<(u8, bool)> {
    None // not read on this system yet
}

/// Percent left, and whether the PC is plugged in. None without a battery.
#[cfg(windows)]
pub fn battery() -> Option<(u8, bool)> {
    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetSystemPowerStatus(&mut status) } != 0;
    (ok && status.BatteryLifePercent <= 100).then_some((status.BatteryLifePercent, status.ACLineStatus == 1))
}

/// A warning at 20 % and another at 10 %, once each until it is plugged in.
/// `warned` is the level last warned about, 100 for none.
pub fn low_battery(battery: Option<(u8, bool)>, warned: &mut u8) -> Option<String> {
    let (percent, plugged) = battery?;
    if plugged {
        *warned = 100;
    }
    let level = if percent <= 10 { 10 } else { 20 };
    if plugged || percent > 20 || level >= *warned {
        return None;
    }
    *warned = level;
    Some(pick!(
        "The battery is down to {percent}%, sir. You may want to plug in.",
        "Baterai laptop tinggal {percent}%, Tuan. Sebaiknya segera diisi."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_reminder_meant_is_cancelled() {
        let day = now() - now() % DAY + 3 * DAY;
        let one = |hour: i64, text: &str| json!({"at": day + hour * 3600, "text": text});
        let all = [one(7, "Wake up"), one(19, "Wake up"), one(17, "call the bank"), one(17, "call the bank")];
        for (which, wanted) in [
            ("19:00", [false, true, false, false]),
            ("the 19", [false, true, false, false]),
            ("7:00", [true, false, false, false]),
            ("7 AM", [true, false, false, false]),
            ("7pm", [false, true, false, false]),
            ("jam 7 malam", [false, true, false, false]),
            ("Wake up at 7:00", [true, false, false, false]),
            ("bank", [false, false, true, true]),
            ("all", [true; 4]),
            ("all wake up", [true, true, false, false]),
            ("semua", [true; 4]),
            ("all reminders", [true; 4]),
            ("dentist", [false; 4]),
            ("", [false; 4]),
        ] {
            assert_eq!(chosen(&all, which), Ok(wanted.to_vec()), "{which}");
        }
        assert!(chosen(&all, "wake up").is_err_and(|several| several.len() == 2 && several[1].contains("19:00")));
    }

    #[test]
    fn a_timer_keeps_its_length_when_the_clock_changes() {
        assert_eq!(ahead_of_utc() % 900, 0);
        let mut all = [json!({"at": 1000, "ahead_of_utc": 25200}), json!({"at": 1000, "text": "at seven"})];
        keep_length(&mut all, 28800);
        assert_eq!((all[0]["at"].as_i64(), all[1]["at"].as_i64()), (Some(4600), Some(1000)));
        keep_length(&mut all, 28800);
        assert_eq!(all[0]["at"], 4600);
    }

    #[test]
    fn a_reminder_can_be_put_off() {
        for (said, minutes) in [
            ("Tunda 15 menit", 15.0),
            ("Snooze.", 10.0),
            ("Ingatkan lagi setengah jam lagi", 30.0),
            ("Remind me again in 2 hours", 120.0),
            ("Tunda 30 detik", 0.5),
            ("Tunda satu jam ya", 60.0),
            ("Tunda satu setengah jam", 90.0),
            ("Snooze 1.5 hours", 90.0),
            ("Tunda 1 jam 30 menit", 90.0),
        ] {
            assert_eq!(snooze_wanted(said), Some(minutes), "{said}");
        }
        for said in [
            "Tunda rapat besok",
            "Tunda jam 10",
            "Ingatkan lagi jam 7",
            "Ingatkan saya 10 menit lagi",
            "Remind me again about the meeting",
            "10 menit",
        ] {
            assert_eq!(snooze_wanted(said), None, "{said}");
        }
    }

    #[test]
    fn what_is_set_is_told_without_the_model() {
        for (said, timers) in [
            ("Timernya berapa lama lagi?", true),
            ("How much time is left on the timer, Power?", true),
            ("Apa saja pengingat saya?", false),
            ("What reminders do I have?", false),
        ] {
            assert_eq!(list_wanted(said), Some(timers), "{said}");
        }
        for said in ["Pasang timer 10 menit", "Batalkan pengingat saya", "Berapa lama lagi keretanya?", "Ingatkan saya cek timer"] {
            assert_eq!(list_wanted(said), None, "{said}");
        }
    }

    #[test]
    fn the_days_until_a_date_are_counted() {
        let now = seconds(&SYSTEMTIME { wYear: 2026, wMonth: 12, wDay: 29, wHour: 21, ..clock(0) }).unwrap(); // a Tuesday
        for (said, days) in [
            ("Berapa hari lagi tahun baru?", 3),
            ("Berapa hari lagi sampai 17 Agustus?", 231),
            ("How many days until December 29th?", 0),
            ("How many days until the 1st of March, Power?", 62),
            ("How many days until Friday?", 3),
            ("Berapa hari lagi hari Selasa?", 7),
            ("How many days until 29 February", 427),
        ] {
            assert_eq!(days_until(said, now), Some(days), "{said}");
        }
        for said in ["Berapa hari lagi Lebaran?", "Berapa hari lagi paketnya sampai?", "Berapa hari lagi 31 Februari?", "Berapa hari lagi?"]
        {
            assert_eq!(days_until(said, now), None, "{said}");
        }
    }

    #[test]
    fn times_are_understood() {
        let t = |y, mo, d, h, mi| seconds(&SYSTEMTIME { wYear: y, wMonth: mo, wDay: d, wHour: h, wMinute: mi, ..clock(0) }).unwrap();
        let now = t(2026, 12, 31, 21, 30);
        for (args, at) in [
            (json!({"in_minutes": 10}), t(2026, 12, 31, 21, 40)),
            (json!({"in_minutes": "0.5"}), now + 30),
            (json!({"time": "22:00"}), t(2026, 12, 31, 22, 0)),
            (json!({"time": "07.15"}), t(2027, 1, 1, 7, 15)),
            (json!({"in_minutes": 0, "time": "23:00", "day": "tomorrow"}), t(2027, 1, 1, 23, 0)),
            (json!({"time": "9:00", "day": "2027-02-01"}), t(2027, 2, 1, 9, 0)),
            (json!({"time": "8:00", "day": "2026-01-03"}), t(2027, 1, 3, 8, 0)),
            (json!({"time": "2027-01-02 15:00"}), t(2027, 1, 2, 15, 0)),
            (json!({"time": "15:00", "day": "Friday"}), t(2027, 1, 1, 15, 0)),
            (json!({"time": "15:00", "day": "thursday"}), t(2027, 1, 7, 15, 0)), // now is a Thursday evening
        ] {
            assert_eq!(when(&args, now), Ok(at), "{args}");
        }
        for bad in [
            json!({}),
            json!({"time": "25:00"}),
            json!({"time": "20:00", "day": "today"}),
            json!({"time": "9:00", "day": "2027-02-30"}),
            json!({"time": "9:00", "day": "2026-12-25"}),
        ] {
            assert!(when(&bad, now).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_day_is_the_one_the_owner_named() {
        let day = |request: &str, before: &str, guess: &str| {
            let mut args = json!({"time": "20:00", "day": guess});
            correct_day(&mut args, request, before);
            args["day"].as_str().unwrap().to_string()
        };
        assert_eq!(day("Nanti jam 8 malam.", "Ingatkan saya beli susu.", "besok"), "");
        assert_eq!(day("Jam 8 malam.", "Ingatkan saya besok untuk beli susu.", "tomorrow"), "tomorrow");
        assert_eq!(day("Lusa jam 10, bayar listrik.", "", "2026-12-28"), "lusa");
        assert_eq!(day("Hari Jumat jam 3 sore.", "", "friday"), "friday");
    }

    #[test]
    fn a_repeated_reminder_comes_back() {
        let args = |request: &str| {
            let mut args = json!({"time": "07:00", "day": "every day"}); // as the model writes it
            correct_repeat(&mut args, request)
                .map(|()| (args["repeat"].as_str().unwrap_or("-").to_string(), args["day"].as_str().unwrap().to_string()))
        };
        let is = |request: &str, repeat: &str, day: &str| assert_eq!(args(request), Ok((repeat.into(), day.into())), "{request}");
        is("Ingatkan saya minum obat setiap hari jam 7 pagi", "day", "");
        is("Tiap malam jam 9 ingatkan kunci pintu", "day", "");
        is("Bangunkan saya tiap hari kerja jam 5", "workday", "");
        is("Setiap hari Senin jam 9 ingatkan rapat", "week", "senin");
        is("Remind me every Friday at 4 to back up", "week", "friday");
        is("Ingatkan saya jam 7", "-", "every day");
        assert!(args("Ingatkan saya minum setiap 30 menit").is_err());

        let friday = seconds(&SYSTEMTIME { wYear: 2027, wMonth: 1, wDay: 1, wHour: 7, ..clock(0) }).unwrap();
        assert_eq!(again(friday, "day", friday), friday + DAY);
        assert_eq!(again(friday, "workday", friday), friday + 3 * DAY);
        assert_eq!(again(friday, "week", friday + 20 * DAY), friday + 21 * DAY); // the PC was off for weeks: once, not thrice
        assert_eq!(again(friday, "day", friday - 60), friday);
        assert_eq!(rhythm(friday, "week"), "every friday at 07:00");
    }

    #[test]
    fn moments_are_said_plainly() {
        let now = 13_442_760_000 / DAY * DAY + 20 * 3600;
        for (ahead, said) in
            [(30, "in 30 seconds"), (60, "in 1 minute"), (600, "in 10 minutes"), (7200, "at 22:00"), (11 * 3600, "tomorrow at 07:00")]
        {
            assert_eq!(moment(now + ahead, now), said);
        }
    }

    #[test]
    fn a_missed_reminder_says_when_it_was() {
        let at = seconds(&SYSTEMTIME { wYear: 2026, wMonth: 12, wDay: 27, wHour: 14, ..clock(0) }).unwrap();
        let reminder = json!({"at": at, "text": "minum obat", "indonesian": true});
        assert_eq!(announce(&reminder, at + 1), "Tuan, saya ingatkan: minum obat.");
        assert_eq!(announce(&reminder, at + 3600), "Tuan, ada pengingat jam 14:00 yang terlewat: minum obat.");
        let meant = |which: &str| chosen(std::slice::from_ref(&reminder), which) == Ok(vec![true]);
        assert!(meant("obat") && !meant("") && !meant("timer"));
    }

    #[test]
    fn the_battery_is_mentioned_twice_at_most() {
        let mut warned = 100;
        let mut says = |percent, plugged| low_battery(Some((percent, plugged)), &mut warned).is_some();
        assert!(!says(21, false) && says(20, false) && !says(15, false) && !says(21, false) && !says(20, false));
        assert!(says(10, false) && !says(9, false));
        assert!(!says(9, true) && says(9, false));
    }
}
