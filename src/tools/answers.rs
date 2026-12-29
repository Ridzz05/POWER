//! Sums, answered at once and exactly: a small model is often wrong about them. Only when every word of the request belongs
//! to one; anything else is the model's.

use crate::lang;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Number(f64),
    Sign(char),
}

/// "2,5" and "1.500" as Indonesians write them, "2.5" and "1,500" as English does.
pub fn number(word: &str, indonesian: bool) -> Option<f64> {
    if !word.starts_with(|c: char| c.is_ascii_digit()) {
        const WORDS: [(&str, &str); 13] = [
            ("nol", "zero"),
            ("satu", "one"),
            ("dua", "two"),
            ("tiga", "three"),
            ("empat", "four"),
            ("lima", "five"),
            ("enam", "six"),
            ("tujuh", "seven"),
            ("delapan", "eight"),
            ("sembilan", "nine"),
            ("sepuluh", "ten"),
            ("sebelas", "eleven"),
            ("duabelas", "twelve"),
        ];
        return WORDS.iter().position(|w| w.0 == word || w.1 == word).map(|n| n as f64);
    }
    let (thousands, decimal) = if indonesian { ('.', ',') } else { (',', '.') };
    // "1.500.000": groups of three after a first one that is not zero. "0.125" and "2.71999" are decimals in any language.
    let grouped = |sign: char| {
        let whole = word.split(if sign == '.' { ',' } else { '.' }).next().unwrap_or_default();
        let (first, others) = whole.split_once(sign).unwrap_or((whole, "000"));
        first.len() <= 3 && first != "0" && others.split(sign).all(|part| part.len() == 3 && part.bytes().all(|b| b.is_ascii_digit()))
    };
    // "2.5" in an Indonesian sentence can only be a decimal.
    let decimal = if word.contains(thousands) && !grouped(thousands) { thousands } else { decimal };
    word.chars()
        .filter(|&c| c == decimal || !matches!(c, '.' | ','))
        .map(|c| if c == decimal { '.' } else { c })
        .collect::<String>()
        .parse()
        .ok()
}

/// The signs as they are said or written, longer ones first.
const SIGNS: &[(&str, &str)] = &[
    ("divided by", "/"),
    ("multiplied by", "*"),
    ("dibagi dengan", "/"),
    ("dikali dengan", "*"),
    ("sama dengan berapa", " "),
    ("persen dari", "% * "),
    ("% dari", "% * "),
    ("percent of", "% * "),
    ("% of", "% * "),
    ("+", " + "),
    ("^", " ^ "),
    ("×", " * "),
    ("÷", " / "),
    ("*", " * "),
    ("/", " / "),
    ("%", " % "),
    ("=", " "),
    ("(", " ( "),
    (")", " ) "),
];

fn scale(word: &str) -> Option<f64> {
    match word {
        "ribu" | "thousand" => Some(1e3),
        "juta" | "million" => Some(1e6),
        "miliar" | "milyar" | "billion" => Some(1e9),
        _ => None,
    }
}

fn parts(request: &str, indonesian: bool) -> Option<Vec<Part>> {
    let mut text = request.trim().trim_end_matches(['.', '?', '!']).to_lowercase().replace("'s", " is");
    // Dates, and "always"; and one number as a part of another, which is no sum of these signs.
    let part_of = ["berapa persen", "berapa %", "what percent", "what %"];
    if text.matches('/').count() > 1 || ["9/11", "24/7"].iter().chain(&part_of).any(|said| text.contains(said)) {
        return None;
    }
    for (said, sign) in SIGNS {
        text = text.replace(said, sign);
    }
    let mut found = Vec::new();
    for word in text.split_whitespace().map(|w| w.trim_end_matches(',')) {
        if let Some(times) = scale(word) {
            let Some(Part::Number(last)) = found.last_mut() else { return None };
            *last *= times;
            continue;
        }
        found.push(Part::Sign(match word {
            "kali" | "dikali" | "dikalikan" | "times" | "x" | "*" => '*',
            "bagi" | "dibagi" | "per" | "over" | "/" => '/',
            "tambah" | "ditambah" | "plus" | "+" => '+',
            "kurang" | "dikurangi" | "dikurang" | "minus" | "-" => '-',
            "pangkat" | "^" => '^',
            "persen" | "percent" | "%" => '%',
            "(" | ")" => return None,
            "berapa" | "hitung" | "hitungkan" | "itu" | "hasil" | "hasilnya" | "dari" | "what" | "is" | "calculate" | "how" | "much"
            | "tolong" | "coba" | "please" | "power" | "equals" | "sekarang" => continue,
            _ => {
                // A minus written against its number: "10 -3".
                let less = word.strip_prefix('-').and_then(|rest| number(rest, indonesian));
                if less.is_some() {
                    found.push(Part::Sign('-'));
                }
                found.push(Part::Number(less.or_else(|| number(word, indonesian))?));
                continue;
            }
        }));
    }
    Some(found)
}

/// Powers first, then times and divided, then plus and minus. "200 minus 10%" takes a tenth of the 200 off, as it is meant.
fn work_out(parts: &[Part]) -> Option<f64> {
    if let [rest @ .., Part::Sign(sign @ ('+' | '-')), Part::Number(part), Part::Sign('%')] = parts {
        let whole = match rest {
            [Part::Number(whole)] => *whole,
            _ => work_out(rest)?,
        };
        return Some(whole * (1.0 + if *sign == '+' { *part } else { -part } / 100.0));
    }
    let (mut numbers, mut signs) = numbers_and_signs(parts)?;
    for of_equal_rank in ["^", "*/", "+-"] {
        let mut at = 0;
        while at < signs.len() {
            if of_equal_rank.contains(signs[at]) {
                let (a, b) = (numbers[at], numbers.remove(at + 1));
                numbers[at] = match signs.remove(at) {
                    '^' => a.powf(b),
                    '*' => a * b,
                    '/' => a / b,
                    '+' => a + b,
                    _ => a - b,
                };
            } else {
                at += 1;
            }
        }
    }
    numbers.pop()
}

/// The numbers, with a percentage as its part of one, and the signs between them.
fn numbers_and_signs(parts: &[Part]) -> Option<(Vec<f64>, Vec<char>)> {
    let mut numbers = Vec::new();
    let mut signs = Vec::new();
    let mut percent = Vec::new();
    for part in parts {
        match *part {
            Part::Number(n) if numbers.len() == signs.len() => {
                numbers.push(n);
                percent.push(false);
            }
            Part::Sign('%') if numbers.len() == signs.len() + 1 => *percent.last_mut()? = true,
            Part::Sign(sign) if numbers.len() == signs.len() + 1 => signs.push(sign),
            _ => return None,
        }
    }
    if signs.is_empty() || numbers.len() != signs.len() + 1 {
        return None;
    }
    // Anywhere else it is unclear what a percentage is added to: "200 minus 10% plus 5".
    let beside = |at: usize| [at.checked_sub(1), Some(at)].into_iter().flatten().filter_map(|s| signs.get(s)).any(|s| "+-".contains(*s));
    if (0..percent.len()).any(|at| percent[at] && beside(at)) {
        return None;
    }
    for (n, part) in numbers.iter_mut().zip(&percent) {
        *n /= if *part { 100.0 } else { 1.0 };
    }
    Some((numbers, signs))
}

/// With separators as the language writes them, and four decimals at most, or three digits that count when it is tiny.
pub fn written(n: f64, indonesian: bool) -> String {
    let tiny = n != 0.0 && n.abs() < 0.1;
    let places = if tiny { (-n.abs().log10()).ceil().min(10.0) as usize + 2 } else { 4 };
    let text = format!("{:.places$}", n.abs());
    let (whole, rest) = text.split_once('.').unwrap_or((&text, ""));
    let mut grouped = String::new();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            grouped.push(if indonesian { '.' } else { ',' });
        }
        grouped.push(digit);
    }
    let rest = rest.trim_end_matches('0');
    if !rest.is_empty() {
        grouped.push(if indonesian { ',' } else { '.' });
        grouped.push_str(rest);
    }
    format!("{}{grouped}", if n < 0.0 && grouped != "0" { "-" } else { "" })
}

/// The minutes in what was said, "an hour", "1 jam 30 menit", "satu setengah jam", and the words that do not belong to them.
/// None when a number is something else: "jam 10" is a time of day.
pub fn duration<'a>(words: &[&'a str]) -> Option<(Option<f64>, Vec<&'a str>)> {
    let (mut total, mut amount, mut rest) = (None, None, Vec::new());
    for (at, &word) in words.iter().enumerate() {
        let unit = |word: &str| match word {
            "detik" | "second" | "seconds" => Some(1.0 / 60.0),
            "menit" | "minute" | "minutes" => Some(1.0),
            "jam" | "hour" | "hours" => Some(60.0),
            _ => None,
        };
        if let Some(unit) = unit(word) {
            total = Some(total.unwrap_or(0.0) + amount.take()? * unit);
            continue;
        }
        match word {
            "sejam" => total = Some(total.unwrap_or(0.0) + 60.0),
            "setengah" | "half" => amount = Some(amount.unwrap_or(0.0) + 0.5),
            "and" | "a" | "an" if amount.is_some() => {}
            "a" | "an" if words.get(at + 1).is_some_and(|next| unit(next).is_some()) => amount = Some(1.0),
            _ => match word.replace(',', ".").parse().ok().or_else(|| number(word, true)) {
                Some(n) if amount.replace(n).is_some() => return None,
                Some(_) => {}
                None => rest.push(word),
            },
        }
    }
    (amount.is_none() && total.is_none_or(|m| m > 0.0 && m <= 1440.0)).then_some((total, rest))
}

/// What is measured, how many of the base unit one is, and the names it goes by. The first two names are the ones said.
const UNITS: [(char, f64, &[&str]); 36] = [
    ('l', 0.001, &["millimeters", "milimeter", "mm", "millimeter", "millimetres"]),
    ('l', 0.01, &["centimeters", "sentimeter", "cm", "centimeter", "centimetres", "senti"]),
    ('l', 1.0, &["meters", "meter", "m", "metre", "metres"]),
    ('l', 1000.0, &["kilometers", "kilometer", "km", "kilometres", "kilometre", "kilo meter"]),
    ('l', 0.0254, &["inches", "inci", "inch", "in", "inchi"]),
    ('l', 0.3048, &["feet", "kaki", "foot", "ft"]),
    ('l', 0.9144, &["yards", "yard", "yd"]),
    ('l', 1609.344, &["miles", "mil", "mile", "mi"]),
    ('w', 0.001, &["milligrams", "miligram", "mg", "milligram"]),
    ('w', 1.0, &["grams", "gram", "g", "gr"]),
    ('w', 100.0, &["hectograms", "ons", "hectogram"]),
    ('w', 1000.0, &["kilograms", "kilogram", "kg", "kilo", "kilos"]),
    ('w', 100_000.0, &["quintals", "kuintal", "kwintal", "quintal"]),
    ('w', 1_000_000.0, &["tonnes", "ton", "tonne", "tons"]),
    ('w', 28.349523125, &["ounces", "ounce", "oz"]),
    ('w', 453.59237, &["pounds", "pon", "pound", "lb", "lbs"]),
    ('v', 0.001, &["milliliters", "mililiter", "ml", "milliliter", "millilitres"]),
    ('v', 1.0, &["liters", "liter", "l", "litre", "litres"]),
    ('v', 3.785411784, &["gallons", "galon", "gallon"]),
    ('v', 0.2365882365, &["cups", "cangkir", "cup"]),
    ('a', 1.0, &["square meters", "meter persegi", "m2", "square meter"]),
    ('a', 10_000.0, &["hectares", "hektar", "hectare", "hektare", "ha"]),
    ('a', 4046.8564224, &["acres", "acre", "ekar"]),
    ('t', 1.0, &["seconds", "detik", "second"]),
    ('t', 60.0, &["minutes", "menit", "minute"]),
    ('t', 3600.0, &["hours", "jam", "hour"]),
    ('t', 86_400.0, &["days", "hari", "day"]),
    ('t', 604_800.0, &["weeks", "minggu", "week", "pekan"]),
    ('s', 1.0, &["meters per second", "meter per detik", "m/s", "meters/s", "meter/s", "meter/detik"]),
    ('s', 1.0 / 3.6, &["kilometers per hour", "kilometer per jam", "km/h", "km/jam", "kmh", "kph", "kilometers/h", "kilometer/jam"]),
    ('s', 0.44704, &["miles per hour", "mil per jam", "mph", "miles/h", "mil/jam"]),
    ('s', 1852.0 / 3600.0, &["knots", "knot"]),
    ('d', 1.0 / 1024.0, &["kilobytes", "kilobyte", "kb"]),
    ('d', 1.0, &["megabytes", "megabyte", "mb"]),
    ('d', 1024.0, &["gigabytes", "gigabyte", "gb"]),
    ('d', 1_048_576.0, &["terabytes", "terabyte", "tb"]),
];

/// Currencies by their codes. The first two names are the ones said, in English and in Indonesian.
const MONEY: [(&str, &[&str]); 16] = [
    ("USD", &["dollars", "dolar", "dollar", "usd", "bucks"]),
    ("IDR", &["rupiah", "rupiah", "idr", "rp", "rupiahs"]),
    ("EUR", &["euros", "euro", "eur"]),
    ("JPY", &["yen", "yen", "jpy"]),
    ("SGD", &["singapore dollars", "dolar singapura", "singapore dollar", "sgd"]),
    ("MYR", &["ringgit", "ringgit", "myr"]),
    ("GBP", &["pounds sterling", "pound sterling", "poundsterling", "british pounds", "gbp"]),
    ("AUD", &["australian dollars", "dolar australia", "australian dollar", "aud"]),
    ("CNY", &["yuan", "yuan", "cny", "renminbi"]),
    ("KRW", &["won", "won", "krw"]),
    ("THB", &["baht", "baht", "thb"]),
    ("INR", &["rupees", "rupee", "inr"]),
    ("PHP", &["pesos", "peso", "php"]),
    ("CHF", &["francs", "franc", "chf"]),
    ("HKD", &["hong kong dollars", "dolar hong kong", "hkd"]),
    ("CAD", &["canadian dollars", "dolar kanada", "canadian dollar", "cad"]),
];

/// A unit of measure, a scale of temperature (C, F or K), or a currency.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Unit {
    Measure(usize),
    Degrees(char),
    Money(usize),
}

fn unit(word: &str) -> Option<Unit> {
    match word {
        "celsius" | "celcius" | "selsius" | "c" | "°c" => return Some(Unit::Degrees('C')),
        "fahrenheit" | "f" | "°f" => return Some(Unit::Degrees('F')),
        "kelvin" | "k" => return Some(Unit::Degrees('K')),
        _ => {}
    }
    let money = || MONEY.iter().position(|m| m.1.contains(&word)).map(Unit::Money);
    UNITS.iter().position(|u| u.2.contains(&word)).map(Unit::Measure).or_else(money)
}

/// "5 mil berapa kilometer", "how many cups are in 2 liters": how much, of what, and in what. The unit after the number is
/// the one that is known.
fn conversion(request: &str, indonesian: bool) -> Option<(f64, Unit, Unit)> {
    let text = unit_signs(request);
    let words = units_last(&text);
    let (mut amount, mut known, mut wanted, mut at) = (None, None, None, 0);
    while at < words.len() {
        // Names of two words before those of one: "dolar singapura".
        let two = words.get(at..at + 2).map(|pair| pair.join(" ")).and_then(|pair| unit(&pair));
        // "In" is an inch only straight after a number.
        let one = unit(words[at]).filter(|_| words[at] != "in" || amount.is_some() && known.is_none());
        if let Some(found) = two.or(one) {
            at += if two.is_some() { 2 } else { 1 };
            let place = if amount.is_some() && known.is_none() { &mut known } else { &mut wanted };
            if place.replace(found).is_some() {
                return None;
            }
            continue;
        }
        match words[at] {
            "ribu" | "thousand" => amount = Some(amount? * 1e3),
            "juta" | "million" => amount = Some(amount? * 1e6),
            "berapa" | "konversi" | "konversikan" | "ubah" | "ke" | "dalam" | "jadi" | "menjadi" | "sama" | "dengan" | "itu" | "ada"
            | "kalau" | "derajat" | "degrees" | "degree" | "convert" | "to" | "in" | "into" | "is" | "are" | "there" | "how" | "many"
            | "much" | "what" | "what's" | "tolong" | "please" | "power" | "sekarang" | "worth" => {}
            // "How many cups in a liter", "satu mil" is a number of its own.
            "a" | "an" if amount.is_none() => amount = Some(1.0),
            word => {
                let n = match word.strip_prefix('-') {
                    Some(rest) => -number(rest, indonesian)?,
                    None => number(word, indonesian)?,
                };
                if amount.replace(n).is_some() {
                    return None;
                }
            }
        }
        at += 1;
    }
    Some((amount?, known?, wanted?))
}

/// "$" and "km per jam" as units of at most two words, as they are looked up.
fn unit_signs(request: &str) -> String {
    let text = request.trim().trim_end_matches(['.', '?', '!']).to_lowercase().replace("rp.", "rp ");
    let speeds = [(" per jam", "/jam"), (" per hour", "/h"), (" per detik", "/detik"), (" per second", "/s")];
    let signs = speeds.into_iter().chain([("$", " dollar "), ("€", " euro "), ("£", " gbp ")]);
    signs.fold(text, |text, (sign, name)| text.replace(sign, name))
}

/// Said in front of its number, "$5 million" or "USD 100", a currency is put behind it. Not in "berapa rupiah 100 dolar".
fn units_last(text: &str) -> Vec<&str> {
    let starts_with_digit = |word: &str| word.starts_with(|c: char| c.is_ascii_digit());
    let mut words: Vec<&str> = Vec::new();
    for word in text.split_whitespace().map(|w| w.trim_end_matches(',')) {
        match word.strip_prefix("rp").filter(|rest| starts_with_digit(rest)) {
            Some(rest) => words.extend(["rp", rest]),
            None => words.push(word),
        }
    }
    let is_money = |words: &[&str]| matches!(unit(&words.join(" ")), Some(Unit::Money(_)));
    let mut at = 0;
    while at + 1 < words.len() {
        let scaled = words.get(at + 2).is_some_and(|w| matches!(*w, "ribu" | "thousand" | "juta" | "million"));
        let last = at + 1 + usize::from(scaled);
        let named = |many: usize| words.get(last + 1..last + 1 + many).is_some_and(is_money);
        if is_money(&words[at..=at]) && starts_with_digit(words[at + 1]) && !named(1) && !named(2) {
            words[at..=last].rotate_left(1);
            at = last;
        }
        at += 1;
    }
    words
}

fn converted(amount: f64, from: Unit, to: Unit, rate: impl FnOnce(&str, &str) -> Result<f64, String>) -> Option<Result<f64, String>> {
    Some(Ok(match (from, to) {
        (Unit::Measure(a), Unit::Measure(b)) if UNITS[a].0 == UNITS[b].0 => amount * UNITS[a].1 / UNITS[b].1,
        (Unit::Degrees(a), Unit::Degrees(b)) => {
            let celsius = match a {
                'F' => (amount - 32.0) / 1.8,
                'K' => amount - 273.15,
                _ => amount,
            };
            match b {
                'F' => celsius * 1.8 + 32.0,
                'K' => celsius + 273.15,
                _ => celsius,
            }
        }
        (Unit::Money(a), Unit::Money(b)) if a != b => return Some(rate(MONEY[a].0, MONEY[b].0).map(|rate| amount * rate)),
        _ => return None,
    }))
}

fn spoken(amount: f64, unit: Unit, indonesian: bool) -> String {
    // Two decimals are plenty for what is measured, but not for what is tiny.
    let amount = written(if amount.abs() < 0.1 { amount } else { (amount * 100.0).round() / 100.0 }, indonesian);
    // "1 mile", not "1 miles".
    let named = |names: &[&str]| match names[usize::from(indonesian)] {
        "inches" if amount == "1" => "inch".into(),
        "feet" if amount == "1" => "foot".into(),
        "pounds sterling" if amount == "1" => "pound sterling".into(),
        name if amount == "1" && !indonesian => name.replace("s per ", " per ").trim_end_matches('s').to_string(),
        name => name.to_string(),
    };
    match unit {
        Unit::Measure(at) => format!("{amount} {}", named(UNITS[at].2)),
        Unit::Degrees(scale) => {
            let name = [("C", "Celsius"), ("F", "Fahrenheit"), ("K", "Kelvin")].iter().find(|n| n.0.starts_with(scale)).map_or("", |n| n.1);
            format!("{amount} {} {name}", if indonesian { "derajat" } else { "degrees" })
                .replace("degrees Kelvin", "Kelvin")
                .replace("derajat Kelvin", "Kelvin")
        }
        Unit::Money(at) => format!("{amount} {}", named(MONEY[at].1)),
    }
}

/// Lengths, weights, volumes, areas, times, sizes of files, temperatures, and money at the European Central Bank's last rate.
pub fn convert(request: &str) -> Option<String> {
    let indonesian = lang::indonesian();
    let (amount, from, to) = conversion(request, indonesian)?;
    let answer = converted(amount, from, to, super::web::rate)?;
    Some(match answer {
        Ok(answer) => {
            let about = if matches!(to, Unit::Money(_)) { lang::pick("about ", "sekitar ") } else { "" };
            let (from, to) = (spoken(amount, from, indonesian), spoken(answer, to, indonesian));
            if indonesian {
                format!("{from} sama dengan {about}{to}, Tuan.")
            } else {
                format!("{from} is {about}{to}, sir.")
            }
        }
        Err(why) => why,
    })
}

/// "Jam berapa sekarang?", "what's the date?", "jam berapa di Tokyo?": None for the city means here.
#[derive(Debug, PartialEq)]
pub enum Clock {
    Time(Option<String>),
    Date,
    /// The date so many days from now.
    Day(i64),
}

/// "Besok hari apa", "what is the date tomorrow", "10 hari lagi tanggal berapa": how many days from now.
fn other_day(text: &str) -> Option<i64> {
    let text = text.replace("the day after tomorrow", "lusa").replace("day after tomorrow", "lusa");
    let (mut asked, mut named, mut amount, mut days) = (false, false, None, None);
    for word in text.split_whitespace() {
        let said = match word {
            "besok" | "tomorrow" => 1,
            "lusa" => 2,
            "kemarin" | "yesterday" => -1,
            "hari" | "day" | "days" if amount.is_some() => amount.take()?,
            "minggu" | "week" | "weeks" if amount.is_some() => amount.take()? * 7,
            "hari" | "tanggal" | "day" | "date" => {
                named = true;
                continue;
            }
            "apa" | "berapa" | "what" => {
                asked = true;
                continue;
            }
            "the" | "is" | "it" | "was" | "will" | "be" | "in" | "from" | "lagi" | "itu" => continue,
            _ => {
                let n = number(word, true).filter(|n| n.fract() == 0.0 && *n <= 3650.0)?;
                if amount.replace(n as i64).is_some() {
                    return None;
                }
                continue;
            }
        };
        if days.replace(said).is_some() {
            return None;
        }
    }
    days.filter(|_| asked && named && amount.is_none())
}

pub fn clock_wanted(request: &str) -> Option<Clock> {
    let text = request.trim().trim_end_matches(['.', '?', '!']).to_lowercase().replace("what's", "what is").replace(',', "");
    let text =
        text.replace("right now", "").replace("at the moment", "").replace("di sini", "").replace(" here", "").replace("saat ini", "");
    let words: Vec<&str> =
        text.split_whitespace().filter(|w| !matches!(*w, "power" | "sekarang" | "ini" | "now" | "ya" | "sih" | "tolong")).collect();
    let text = words.join(" ");
    for lead in ["jam berapa di ", "pukul berapa di ", "what time is it in ", "what is the time in ", "what is the time at "] {
        if let Some(city) = text.strip_prefix(lead).filter(|city| city.split(' ').count() <= 3) {
            return Some(Clock::Time(Some(city.to_string())));
        }
    }
    match text.as_str() {
        "jam berapa" | "pukul berapa" | "what time is it" | "what is the time" | "tell me the time" => Some(Clock::Time(None)),
        "tanggal berapa"
        | "tanggal berapa hari"
        | "hari tanggal berapa"
        | "hari apa"
        | "hari hari apa"
        | "what is the date"
        | "what is the date today"
        | "what day is it"
        | "what day is it today"
        | "what is today"
        | "what date is it"
        | "what is today is date"
        | "what is todays date" => Some(Clock::Date),
        _ => other_day(&text).map(Clock::Day),
    }
}

/// "Akar 144", "what is the square root of 2".
fn root(request: &str, indonesian: bool) -> Option<f64> {
    let text = request.trim().trim_end_matches(['.', '?', '!']).to_lowercase().replace("what's", "what is").replace('√', "akar ");
    let idle = ["berapa", "hitung", "tolong", "coba", "dari", "power", "what", "is", "the", "of", "calculate", "please"];
    match text.split_whitespace().filter(|w| !idle.contains(w)).collect::<Vec<_>>()[..] {
        ["akar", n] | ["akar", "kuadrat", n] | ["akar", "pangkat", "dua" | "2", n] | ["square", "root", n] => {
            Some(number(n, indonesian)?.sqrt())
        }
        _ => None,
    }
}

/// "20 berapa persen dari 80", "what percent of 80 is 20": the whole is the number after "dari" or "of".
fn share(request: &str, indonesian: bool) -> Option<f64> {
    let text = request.trim().trim_end_matches(['.', '?', '!']).to_lowercase().replace("percentage", "persen");
    let text = text.replace("percent", "persen").replace('%', " persen ");
    let words: Vec<&str> = text.split_whitespace().map(|w| w.trim_end_matches(',')).collect();
    if !words.windows(2).any(|two| matches!(two, ["berapa" | "what", "persen"])) {
        return None;
    }
    let mut numbers: Vec<(f64, bool)> = Vec::new();
    for (at, &word) in words.iter().enumerate() {
        match word {
            "berapa" | "what" | "persen" | "dari" | "of" | "is" | "itu" | "adalah" | "hitung" | "tolong" | "please" | "power" => {}
            "ribu" | "thousand" => numbers.last_mut()?.0 *= 1e3,
            "juta" | "million" => numbers.last_mut()?.0 *= 1e6,
            _ => numbers.push((number(word, indonesian)?, at > 0 && matches!(words[at - 1], "dari" | "of"))),
        }
    }
    match numbers[..] {
        [(part, false), (whole, true)] | [(whole, true), (part, false)] => Some((part / whole * 10_000.0).round() / 100.0),
        _ => None,
    }
}

pub fn sum(request: &str) -> Option<String> {
    let indonesian = lang::indonesian();
    let share = share(request, indonesian);
    let answer = share.or_else(|| root(request, indonesian)).or_else(|| work_out(&parts(request, indonesian)?))?;
    Some(if !answer.is_finite() {
        lang::pick("That has no answer, sir.", "Itu tidak ada hasilnya, Tuan.").into()
    } else if share.is_some() {
        format!("{}{}", written(answer, indonesian), lang::pick(" percent, sir.", " persen, Tuan."))
    } else if indonesian {
        format!("Hasilnya {}, Tuan.", written(answer, true))
    } else {
        format!("That is {}, sir.", written(answer, false))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_are_converted() {
        let answer = |request: &str, indonesian: bool| {
            let (amount, from, to) = conversion(request, indonesian)?;
            Some(spoken(converted(amount, from, to, |_, _| Ok(16_000.0))?.ok()?, to, indonesian))
        };
        for (request, indonesian, wanted) in [
            ("5 mil berapa kilometer?", true, "8,05 kilometer"),
            ("Berapa gram 2,5 kilo?", true, "2.500 gram"),
            ("Convert 6 feet to centimeters", false, "182.88 centimeters"),
            ("How many cups are in a liter?", false, "4.23 cups"),
            ("What is 100 fahrenheit in celsius?", false, "37.78 degrees Celsius"),
            ("30 derajat celsius berapa fahrenheit", true, "86 derajat Fahrenheit"),
            ("10 in to cm", false, "25.4 centimeters"),
            ("100 dolar berapa rupiah?", true, "1.600.000 rupiah"),
            ("2 dolar singapura ke rupiah", true, "32.000 rupiah"),
            ("$100 berapa rupiah?", true, "1.600.000 rupiah"),
            ("Rp50.000 berapa dolar?", true, "800.000.000 dolar"),
            ("How much is $2 million in euros?", false, "32,000,000,000 euros"),
            ("-40 celsius to fahrenheit", false, "-40 degrees Fahrenheit"),
            ("1.609344 km in miles", false, "1 mile"),
            ("Rp 50.000 berapa dolar?", true, "800.000.000 dolar"),
            ("USD 100 to IDR", false, "1,600,000 rupiah"),
            ("Berapa rupiah 100 dolar singapura", true, "1.600.000 rupiah"),
            ("1 mm berapa kilometer?", true, "0,000001 kilometer"),
            ("100 km/jam berapa mph?", true, "62,14 mil per jam"),
            ("How many miles per hour is 100 kilometers per hour?", false, "62.14 miles per hour"),
            ("10 meter per detik ke kilometer per jam", true, "36 kilometer per jam"),
            ("1852 m/s to knots", false, "3,600 knots"),
            ("2 mb berapa kilobyte", true, "2.048 kilobyte"),
        ] {
            assert_eq!(answer(request, indonesian).unwrap_or_default(), wanted, "{request}");
        }
        for not in [
            "Berapa jam lagi?",
            "5 kilo berapa meter",
            "Ingatkan 10 menit lagi",
            "How many days until Friday",
            "Harga 1 gram emas berapa rupiah",
        ] {
            assert_eq!(answer(not, true), None, "{not}");
        }
    }

    #[test]
    fn numbers_are_read_in_either_way_of_writing() {
        for (word, indonesian, n) in [
            ("0.125", true, 0.125),
            ("2.71999", true, 2.71999),
            ("0,125", false, 0.125),
            ("1.500", true, 1500.0),
            ("2.500.000,75", true, 2_500_000.75),
            ("1,500.5", false, 1500.5),
            ("36.65", true, 36.65),
        ] {
            assert_eq!(number(word, indonesian), Some(n), "{word}");
        }
        for word in ["36.65°c", "1,50€", "1.abé"] {
            assert_eq!((number(word, true), number(word, false)), (None, None), "{word}");
        }
        assert_eq!(written(0.000054262, true), "0,0000543");
    }

    #[test]
    fn what_only_looks_like_a_sum_is_left_to_the_model() {
        let sum = |request: &str| work_out(&parts(request, true)?).map(|n| written(n, true));
        for said in ["20 berapa persen dari 80?", "20 is what percent of 80?", "What is 9/11?", "28/12/2026", "200 minus 10% plus 5"] {
            assert_eq!(sum(said), None, "{said}");
        }
        assert_eq!(sum("100 plus 50 minus 10%").as_deref(), Some("135"));
        assert_eq!(sum("200 ribu dikali 2 dikurangi 10 persen").as_deref(), Some("360.000"));
        assert_eq!(sum("berapa 0.125 kali 8").as_deref(), Some("1"));
    }

    #[test]
    fn square_roots_are_worked_out() {
        for (said, n) in [("Berapa akar 144?", 12.0), ("Akar kuadrat dari 2,25", 1.5), ("What's the square root of 81?", 9.0), ("√16", 4.0)]
        {
            assert_eq!(root(said, true), Some(n), "{said}");
        }
        for said in ["Akar masalahnya apa?", "akar 144 tambah 2", "akar pohon"] {
            assert_eq!(root(said, true), None, "{said}");
        }
    }

    #[test]
    fn one_number_is_a_share_of_another() {
        for (said, percent) in [
            ("20 berapa persen dari 80?", 25.0),
            ("Berapa persen 50 ribu dari 2 juta?", 2.5),
            ("What percent of 80 is 20?", 25.0),
            ("1 is what % of 3", 33.33),
        ] {
            assert_eq!(share(said, true), Some(percent), "{said}");
        }
        for said in ["Berapa 20 persen dari 80?", "Berapa persen baterai saya?", "Berapa persen dari 80?", "What is 20 percent of 80?"] {
            assert_eq!(share(said, true), None, "{said}");
        }
    }

    #[test]
    fn a_length_of_time_is_told_from_a_time_of_day() {
        for (said, minutes) in [
            ("1 jam 30 menit", 90.0),
            ("satu setengah jam", 90.0),
            ("half an hour", 30.0),
            ("dua jam", 120.0),
            ("an hour", 60.0),
            ("1,5 jam", 90.0),
            ("90 detik", 1.5),
            ("1 minute 30 seconds", 1.5),
        ] {
            assert_eq!(duration(&said.split(' ').collect::<Vec<_>>()), Some((Some(minutes), vec![])), "{said}");
        }
        for said in ["jam 10", "setengah 2 jam", "10", "0 menit", "9000 jam"] {
            assert_eq!(duration(&said.split(' ').collect::<Vec<_>>()), None, "{said}");
        }
        assert_eq!(duration(&["musik"]), Some((None, vec!["musik"])));
    }

    #[test]
    fn the_time_is_known_by_its_words() {
        for (request, wanted) in [
            ("Jam berapa sekarang?", Clock::Time(None)),
            ("What time is it?", Clock::Time(None)),
            ("Jam berapa di sini?", Clock::Time(None)),
            ("What time is it in Tokyo right now?", Clock::Time(Some("tokyo".into()))),
            ("Jam berapa di New York sekarang?", Clock::Time(Some("new york".into()))),
            ("Hari ini tanggal berapa?", Clock::Date),
            ("What's the date today?", Clock::Date),
            ("Besok hari apa?", Clock::Day(1)),
            ("Kemarin tanggal berapa?", Clock::Day(-1)),
            ("What day is the day after tomorrow?", Clock::Day(2)),
            ("10 hari lagi tanggal berapa?", Clock::Day(10)),
            ("What date is it in 2 weeks?", Clock::Day(14)),
        ] {
            assert_eq!(clock_wanted(request), Some(wanted), "{request}");
        }
        for not in [
            "Jam berapa kereta berangkat?",
            "Tanggal berapa lebaran?",
            "Besok ada apa?",
            "Berapa hari lagi?",
            "Besok hari Minggu",
            "What time is it in the movie when they meet",
        ] {
            assert_eq!(clock_wanted(not), None, "{not}");
        }
    }

    #[test]
    fn sums_are_worked_out() {
        let answer =
            |request: &str, indonesian: bool| parts(request, indonesian).and_then(|p| work_out(&p)).map(|n| written(n, indonesian));
        for (request, indonesian, wanted) in [
            ("Berapa 25 kali 4?", true, "100"),
            ("Berapa 15 persen dari 240 ribu?", true, "36.000"),
            ("Hitung 2,5 juta dibagi 12", true, "208.333,3333"),
            ("1.500 tambah 2.5", true, "1.502,5"),
            ("dua tambah dua berapa", true, "4"),
            ("What's 12.5% of 1,200?", false, "150"),
            ("What is 2 plus 3 times 4", false, "14"),
            ("200 minus 10%", false, "180"),
            ("1,25° plus 1", false, ""),
            ("10 - 4 - 3", false, "3"),
            ("5-8", false, ""),
        ] {
            assert_eq!(answer(request, indonesian).unwrap_or_default(), wanted, "{request}");
        }
        for not in [
            "Berapa harga emas hari ini?",
            "What is 25?",
            "Jam 7 kurang 10 bangunkan saya",
            "Volume 50",
            "Play 2 times",
            "plus minus",
            "10 per",
        ] {
            assert_eq!(answer(not, false), None, "{not}");
        }
        assert_eq!(written(f64::from(-1234567) / 1000.0, false), "-1,234.567");
    }
}
