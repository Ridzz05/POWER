//! Sums, answered at once and exactly: a small model is often wrong about them. Only when every word of the request belongs
//! to one; anything else is the model's.

use crate::lang;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Number(f64),
    Sign(char),
}

/// "2,5" and "1.500" as Indonesians write them, "2.5" and "1,500" as English does.
fn number(word: &str, indonesian: bool) -> Option<f64> {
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
    let grouped = |sign: char| word.split(sign).skip(1).all(|part| part.len() >= 3 && part.as_bytes()[..3].iter().all(u8::is_ascii_digit));
    // "2.5" in an Indonesian sentence can only be a decimal.
    let decimal = if word.contains(thousands) && !grouped(thousands) { thousands } else { decimal };
    word.chars()
        .filter(|&c| c == decimal || !matches!(c, '.' | ','))
        .map(|c| if c == decimal { '.' } else { c })
        .collect::<String>()
        .parse()
        .ok()
}

fn parts(request: &str, indonesian: bool) -> Option<Vec<Part>> {
    let mut text = request.trim().trim_end_matches(['.', '?', '!']).to_lowercase().replace("'s", " is");
    for (said, sign) in [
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
        ("×", " * "),
        ("÷", " / "),
        ("*", " * "),
        ("/", " / "),
        ("%", " % "),
        ("=", " "),
        ("(", " ( "),
        (")", " ) "),
    ] {
        text = text.replace(said, sign);
    }
    let mut found = Vec::new();
    for word in text.split_whitespace().map(|w| w.trim_end_matches(',')) {
        let sign = match word {
            "kali" | "dikali" | "dikalikan" | "times" | "x" | "*" => '*',
            "bagi" | "dibagi" | "per" | "over" | "/" => '/',
            "tambah" | "ditambah" | "plus" | "+" => '+',
            "kurang" | "dikurangi" | "dikurang" | "minus" | "-" => '-',
            "pangkat" | "^" => '^',
            "persen" | "percent" | "%" => '%',
            "(" | ")" => return None,
            "berapa" | "hitung" | "hitungkan" | "itu" | "hasil" | "hasilnya" | "dari" | "what" | "is" | "calculate" | "how" | "much"
            | "tolong" | "coba" | "please" | "power" | "equals" | "sekarang" => continue,
            "ribu" | "thousand" | "juta" | "million" | "miliar" | "milyar" | "billion" => {
                let Some(Part::Number(last)) = found.last_mut() else { return None };
                *last *= match word {
                    "ribu" | "thousand" => 1e3,
                    "juta" | "million" => 1e6,
                    _ => 1e9,
                };
                continue;
            }
            // A minus written against its number: "10 -3".
            _ => match word.strip_prefix('-').and_then(|rest| number(rest, indonesian)) {
                Some(n) => {
                    found.push(Part::Sign('-'));
                    found.push(Part::Number(n));
                    continue;
                }
                None => {
                    found.push(Part::Number(number(word, indonesian)?));
                    continue;
                }
            },
        };
        found.push(Part::Sign(sign));
    }
    Some(found)
}

/// Powers first, then times and divided, then plus and minus. "200 minus 10%" takes a tenth of the 200 off, as it is meant.
fn work_out(parts: &[Part]) -> Option<f64> {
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
    if let ([whole, part], [sign @ ('+' | '-')], [false, true]) = (&numbers[..], &signs[..], &percent[..]) {
        return Some(whole * (1.0 + if *sign == '+' { *part } else { -part } / 100.0));
    }
    for (n, part) in numbers.iter_mut().zip(&percent) {
        *n /= if *part { 100.0 } else { 1.0 };
    }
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

/// With separators as the language writes them, and no more than four decimals.
pub fn written(n: f64, indonesian: bool) -> String {
    let text = format!("{:.4}", n.abs());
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

/// What is measured, how many of the base unit one is, and the names it goes by. The first two names are the ones said.
const UNITS: [(char, f64, &[&str]); 31] = [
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
    let text = request.trim().trim_end_matches(['.', '?', '!']).to_lowercase().replace(['$', '€'], " ").replace(" rp ", " ");
    let words: Vec<&str> = text.split_whitespace().map(|w| w.trim_end_matches(',')).collect();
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
                if amount.replace(number(word, indonesian)?).is_some() {
                    return None;
                }
            }
        }
        at += 1;
    }
    Some((amount?, known?, wanted?))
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
    let places = if amount.abs() < 0.1 { 1e4 } else { 100.0 };
    let amount = written((amount * places).round() / places, indonesian);
    match unit {
        Unit::Measure(at) => format!("{amount} {}", UNITS[at].2[usize::from(indonesian)]),
        Unit::Degrees(scale) => {
            let name = [("C", "Celsius"), ("F", "Fahrenheit"), ("K", "Kelvin")].iter().find(|n| n.0.starts_with(scale)).map_or("", |n| n.1);
            format!("{amount} {} {name}", if indonesian { "derajat" } else { "degrees" })
                .replace("degrees Kelvin", "Kelvin")
                .replace("derajat Kelvin", "Kelvin")
        }
        Unit::Money(at) => format!("{amount} {}", MONEY[at].1[usize::from(indonesian)]),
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
}

pub fn clock_wanted(request: &str) -> Option<Clock> {
    let text = request.trim().trim_end_matches(['.', '?', '!']).to_lowercase().replace("what's", "what is").replace(',', "");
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
        _ => None,
    }
}

pub fn sum(request: &str) -> Option<String> {
    let indonesian = lang::indonesian();
    let answer = work_out(&parts(request, indonesian)?)?;
    Some(if !answer.is_finite() {
        lang::pick("That has no answer, sir.", "Itu tidak ada hasilnya, Tuan.").into()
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
    fn the_time_is_known_by_its_words() {
        for (request, wanted) in [
            ("Jam berapa sekarang?", Clock::Time(None)),
            ("What time is it?", Clock::Time(None)),
            ("Jam berapa di New York sekarang?", Clock::Time(Some("new york".into()))),
            ("Hari ini tanggal berapa?", Clock::Date),
            ("What's the date today?", Clock::Date),
        ] {
            assert_eq!(clock_wanted(request), Some(wanted), "{request}");
        }
        for not in ["Jam berapa kereta berangkat?", "Tanggal berapa lebaran?", "What time is it in the movie when they meet"] {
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
