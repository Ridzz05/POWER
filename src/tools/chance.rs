//! A coin, a die, or a number by chance: a model has favourites, and says seven far too often.

use ring::rand::{SecureRandom, SystemRandom};

use crate::lang;

#[derive(Debug, PartialEq)]
enum Chance {
    Coin,
    /// From the first number to the second, both included.
    Number(u64, u64),
}

/// "Lempar koin", "roll the dice", "pilih angka antara 1 dan 10". Whole requests only: "sebutkan angka 1 sampai 10" is counting.
fn wanted(request: &str) -> Option<Chance> {
    let text = request.to_lowercase().replace(['.', ',', '!', '?', '-'], " ");
    let idle = ["power", "peter", "tolong", "coba", "please", "a", "the", "me", "saya", "dong", "ya", "sebuah"];
    let words: Vec<&str> = text.split_whitespace().filter(|w| !idle.contains(w)).collect();
    match words[..] {
        ["lempar" | "lemparkan" | "flip" | "toss", "koin" | "coin"] => return Some(Chance::Coin),
        ["lempar" | "lemparkan" | "kocok" | "roll" | "throw", "dadu" | "die" | "dice"] => return Some(Chance::Number(1, 6)),
        _ => {}
    }
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let (what, pick) = (["angka", "nomor", "number"], ["acak", "random", "pilih", "pilihkan", "pick", "choose", "give"]);
    let range = ["antara", "dari", "sampai", "hingga", "dan", "between", "from", "to", "and"];
    let known = |w: &&&str| [&what[..], &pick, &range].iter().any(|list| list.contains(w));
    let numbers: Vec<u64> = words.iter().filter(|w| !known(w)).map(|w| w.parse().ok()).collect::<Option<_>>()?;
    match numbers[..] {
        [low, high] if low < high && has(&what) && has(&pick) && has(&range) => Some(Chance::Number(low, high)),
        _ => None,
    }
}

fn between(low: u64, high: u64) -> Option<u64> {
    let mut bytes = [0; 8];
    SystemRandom::new().fill(&mut bytes).ok()?;
    // As a wider number, so that the whole range of u64 fits too.
    Some((low as u128 + u64::from_le_bytes(bytes) as u128 % (high as u128 - low as u128 + 1)) as u64)
}

pub fn asked(request: &str) -> Option<String> {
    let said = match wanted(request)? {
        Chance::Coin if between(0, 1)? == 0 => lang::pick("Heads", "Kepala").into(),
        Chance::Coin => lang::pick("Tails", "Ekor").into(),
        Chance::Number(low, high) => between(low, high)?.to_string(),
    };
    Some(said + lang::pick(", sir.", ", Tuan."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chance_is_asked_for_in_whole_requests() {
        for (said, chance) in [
            ("Lempar koin dong", Chance::Coin),
            ("Flip a coin, Power.", Chance::Coin),
            ("Roll the dice", Chance::Number(1, 6)),
            ("Pilih angka acak 1 sampai 100", Chance::Number(1, 100)),
            ("Pick a number between 5 and 10.", Chance::Number(5, 10)),
        ] {
            assert_eq!(wanted(said), Some(chance), "{said}");
        }
        for said in ["Sebutkan angka 1 sampai 10", "Pick number 3", "Koin apa yang bagus?", "Pilih angka 10 sampai 1"] {
            assert_eq!(wanted(said), None, "{said}");
        }
    }

    #[test]
    fn every_side_of_the_die_comes_up() {
        let mut seen = [0; 7];
        (0..600).for_each(|_| seen[between(1, 6).unwrap() as usize] += 1);
        assert!(seen[0] == 0 && seen[1..].iter().all(|n| *n > 40), "{seen:?}");
        assert!(between(0, u64::MAX).is_some());
    }
}
