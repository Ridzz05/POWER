//! What was said to Power, judged by its words: the wake phrase, "stop", a farewell, an unfinished sentence.

use crate::lang;

fn is_greeting(word: &str) -> bool {
    // "High" is what whisper makes of "hai", and "hello" often of "halo".
    matches!(
        word,
        "hey"
            | "hi"
            | "high"
            | "hello"
            | "hallo"
            | "hay"
            | "okay"
            | "ok"
            | "hai"
            | "hei"
            | "halo"
            | "oke"
            | "嘿"
            | "嗨"
            | "喂"
            | "你好"
            | "您好"
    )
}

/// What whisper makes of a greeting from across the room. Too common as words to count unless the name ends the sentence.
fn is_faint_greeting(word: &str) -> bool {
    matches!(word, "di" | "ke" | "nih" | "hal")
}

/// A name that calls on its own, with no "hey": the owner's name for this voice.
fn is_nickname(word: &str) -> bool {
    // The last two are how it is often heard.
    matches!(word, "peter" | "pieter" | "pitter" | "bitte")
}

fn is_name(word: &str) -> bool {
    word == "power" || is_nickname(word)
}

fn is_stop(word: &str) -> bool {
    matches!(word, "stop" | "berhenti" | "diam" | "setop" | "停" | "停止" | "停下")
}

/// "Peter, stop": said while a task is under way. Nothing else in the sentence, or it is about something else.
pub fn is_stop_order(text: &str) -> bool {
    let said: Vec<String> = words(text)
        .into_iter()
        .filter(|w| !is_name(w))
        .filter(|w| {
            !matches!(
                w.as_str(),
                "please" | "tolong" | "dong" | "ya" | "hey" | "hai" | "halo" | "ok" | "oke" | "now" | "sekarang" | "it" | "dulu"
            )
        })
        .collect();
    !said.is_empty() && said.iter().all(|w| is_stop(w))
}

/// Chinese is written without spaces: "嘿，Power打开" needs them around "Power" to be read.
fn spaced(text: &str) -> String {
    if !lang::has_han(text) {
        return text.into();
    }
    let mut out = String::new();
    let mut before = ' ';
    for c in text.chars() {
        let c = if "，。！？、".contains(c) { ' ' } else { c };
        let joined = lang::is_han(c) && before.is_ascii_alphanumeric() || c.is_ascii_alphanumeric() && lang::is_han(before);
        if joined {
            out.push(' ');
        }
        out.push(c);
        before = c;
    }
    out
}

/// The request after "hey Power" or "hello there", or None when the wake phrase is not there.
pub fn strip_wake(text: &str) -> Option<String> {
    let text = spaced(text);
    let mut words = text.split_whitespace();
    let mut next = || words.next().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase());
    let greeting = next()?;
    if is_nickname(&greeting) {
        return Some(words.collect::<Vec<_>>().join(" "));
    }
    // Sometimes written as one word.
    if let Some(greeting) = ["power", "peter", "pieter", "pitter"].iter().find_map(|name| greeting.strip_suffix(name)) {
        let rest = words.collect::<Vec<_>>().join(" ");
        return (is_greeting(greeting) || is_faint_greeting(greeting) && rest.is_empty()).then_some(rest);
    }
    // "Halo halo Peter": someone who was not heard says it twice. Twice with nothing after it is a call, too.
    let calls = |w: &str| matches!(w, "hey" | "hi" | "hello" | "hallo" | "halo" | "hai" | "hei");
    let mut name = next()?;
    let mut twice = false;
    while calls(&greeting) && calls(&name) {
        twice = true;
        match next() {
            Some(word) => name = word,
            None => return Some(String::new()),
        }
    }
    let rest = words.collect::<Vec<_>>().join(" ");
    let hello = matches!(greeting.as_str(), "hello" | "hallo") && name == "there";
    let hello = hello || twice && name == "there";
    let called = is_name(&name) && (is_greeting(&greeting) || is_faint_greeting(&greeting) && rest.is_empty());
    (hello || called).then_some(rest)
}

/// Without the "uh" or "so," it began with, a simple request needs no model.
pub fn tidy(request: &str) -> String {
    let mut rest = request.trim();
    while let Some((first, after)) = rest.split_once(char::is_whitespace) {
        let word = first.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        let paused = first.ends_with([',', '.', '\u{2026}']);
        let filler = matches!(word.as_str(), "uh" | "um" | "uhm" | "eh" | "hmm" | "hm" | "erm" | "er")
            || paused && matches!(word.as_str(), "so" | "right" | "well" | "alright" | "nah" | "jadi" | "oke" | "okay");
        if !filler {
            break;
        }
        rest = after.trim_start();
    }
    rest.into()
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

#[derive(Debug, PartialEq)]
pub enum Cut {
    Stop,
    Wake,
}

/// Said over Power. Only "stop" and "hey Power" count: without echo cancellation any other speech
/// may be Power's own voice, misheard, and it would cut itself off.
pub fn cut_in(heard: &str, saying: &str) -> Option<Cut> {
    let (heard, saying) = (words(heard), words(saying));
    let mine = |w: &str| saying.iter().any(|s| s == w);
    let called = |p: &[String]| matches!(p[0].as_str(), "hey" | "hai" | "hei" | "high") && is_name(&p[1]) && !mine(&p[1]);
    if heard.windows(2).any(called) {
        return Some(Cut::Wake);
    }
    heard.iter().any(|w| is_stop(w) && !mine(w)).then_some(Cut::Stop)
}

/// The recording of an interruption may begin with what Power was saying: the last few words of
/// it, or whole sentences heard back slightly wrong. Those are dropped.
pub fn strip_echo(text: &str, saying: &str) -> String {
    let saying = words(saying);
    let mut rest = text.trim();
    // Never the last sentence: that is the one the owner is most likely to have said.
    while let Some(end) = rest.find(['.', '!', '?']) {
        let (first, after) = rest.split_at(end + 1);
        let said = words(first);
        let echoed = said.iter().filter(|w| saying.contains(w)).count();
        if after.trim().is_empty() || said.len() < 3 || echoed * 10 < said.len() * 7 {
            break;
        }
        rest = after.trim_start();
    }
    rest.split_whitespace().skip_while(|w| words(w).iter().all(|w| saying.contains(w))).collect::<Vec<_>>().join(" ")
}

/// Said to send Power to sleep until the wake phrase. Nothing said aloud ends the program: with
/// nobody listening there would be no way to call it back.
pub fn is_farewell(request: &str) -> bool {
    let all = words(request);
    // "you", "yourself" and Power's name say who is meant; politeness says nothing.
    let meant = all.iter().any(|w| is_name(w) || matches!(w.as_str(), "yourself" | "self"));
    let rest = all
        .iter()
        .map(String::as_str)
        .filter(|w| !is_name(w))
        .filter(|w| {
            !matches!(
                *w,
                "yourself"
                    | "self"
                    | "you"
                    | "can"
                    | "could"
                    | "just"
                    | "please"
                    | "now"
                    | "ok"
                    | "okay"
                    | "hey"
                    | "sir"
                    | "then"
                    | "dong"
                    | "ya"
                    | "saja"
                    | "aja"
                    | "sekarang"
                    | "tolong"
                    | "coba"
                    | "bisa"
                    | "kamu"
                    | "oke"
                    | "deh"
                    | "tuan"
                    | "yeah"
                    | "yes"
                    | "your"
                    | "bitte"
                    | "bit"
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    // "Sudah. Selamat tinggal", "terima kasih, sampai jumpa".
    let last = ["sudah", "udah", "cukup", "terima kasih", "makasih", "thanks", "thank"]
        .iter()
        .fold(rest.as_str(), |left, w| left.trim_start_matches(w).trim_start());
    let bye = matches!(last, "goodbye" | "good bye" | "bye" | "bye bye" | "selamat tinggal" | "sampai jumpa" | "sampai nanti" | "dadah");
    // "Off" said in any way with nothing else named: "off", "turn it off", "just off turn off". The owner wants all
    // of these to work. Something named, as in "turn off the lights", is not meant for Power.
    let off = rest.split(' ').any(|w| w == "off")
        && rest.split(' ').all(|w| matches!(w, "off" | "turn" | "switch" | "shut" | "down" | "it" | "go" | "power"));
    // "of" is how "off" is often heard, but alone it is nothing: it needs the name.
    bye || off
        || (meant && matches!(rest.as_str(), "of" | "shut up and sleep" | "mati" | "matikan" | "shutdown"))
        || matches!(
            rest.as_str(),
            "再见"
                | "拜拜"
                | "晚安"
                | "睡觉"
                | "去睡觉"
                | "睡觉吧"
                | "go to sleep"
                | "sleep"
                | "go away"
                | "shut down"
                | "tidur"
                | "tidurlah"
                | "tidur dulu"
                | "istirahat"
                | "istirahatlah"
                | "istirahat dulu"
                | "matikan"
                | "matikan dirimu"
                | "matikan diri"
                | "nonaktif"
                | "nonaktifkan dirimu"
                | "tidur sana"
                | "pergi"
                | "pergi sana"
                | "sembunyi"
        )
}

pub fn is_only_stop(request: &str) -> bool {
    let all = words(request);
    !all.is_empty() && all.iter().all(|w| is_stop(w))
}

/// Like `strip_wake`, but the wake phrase may follow the tail end of Power's own sentence.
pub fn after_wake(text: &str) -> Option<String> {
    let all: Vec<&str> = text.split_whitespace().collect();
    (0..all.len()).rev().find_map(|i| strip_wake(&all[i..].join(" ")))
}

/// A pause after "and", "to" or a comma is not the end of the request.
pub fn is_unfinished(text: &str) -> bool {
    let t = text.trim();
    t.ends_with([',', '-'])
        || t.ends_with("...")
        || words(t).last().is_some_and(|w| {
            matches!(
                w.as_str(),
                "and"
                    | "or"
                    | "but"
                    | "then"
                    | "the"
                    | "a"
                    | "an"
                    | "to"
                    | "for"
                    | "with"
                    | "of"
                    | "my"
                    | "dan"
                    | "sama"
                    | "atau"
                    | "tapi"
                    | "lalu"
                    | "terus"
                    | "yang"
                    | "untuk"
                    | "ke"
                    | "di"
                    | "dari"
                    | "dengan"
                    | "warna"
                    | "menjadi"
                    | "pada"
                    | "karena"
                    | "supaya"
                    | "agar"
            )
        })
}

/// Without the notes on sounds Whisper writes among the words, such as "*sad music*" or "[BLANK_AUDIO]".
pub fn untagged(text: &str) -> String {
    let mut kept = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(['*', '[', '(']) {
        let close = match rest.as_bytes()[start] {
            b'*' => '*',
            b'[' => ']',
            _ => ')',
        };
        let Some(length) = rest[start + 1..].find(close) else { break };
        kept.push_str(&rest[..start]);
        rest = &rest[start + 1 + length + 1..];
    }
    kept.push_str(rest);
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whisper writes these for silence and background noise.
pub fn is_noise(text: &str) -> bool {
    let t = text.trim();
    if t.starts_with(['[', '(', '*']) && t.ends_with([']', ')', '*']) {
        return true;
    }
    // Noise is sometimes written as a stray character of another script.
    if !t.chars().any(|c| c.is_ascii_alphanumeric() || lang::chinese_enabled() && lang::is_han(c)) {
        return true;
    }
    let bare: String = t.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
    matches!(
        bare.trim(),
        "" | "you"
            | "bye"
            | "thank you"
            | "thanks for watching"
            | "thank you for watching"
            | "terima kasih"
            | "terima kasih telah menonton"
            | "谢谢观看"
            | "谢谢大家"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_notes_are_left_out() {
        assert_eq!(untagged("*sad music* *fake music* Peter, close it"), "Peter, close it");
        assert_eq!(untagged("Open [BLANK_AUDIO] notepad (upbeat music)"), "Open notepad");
        assert_eq!(untagged("2 * 3"), "2 * 3");
        assert_eq!(untagged("*music*"), "");
    }

    #[test]
    fn a_stop_order_names_nothing_else() {
        for yes in ["Stop.", "Peter, stop!", "Power, stop it", "Berhenti dulu, Peter", "Stop, stop."] {
            assert!(is_stop_order(yes), "{yes}");
        }
        for no in ["Peter", "stop the video", "jangan berhenti", "please"] {
            assert!(!is_stop_order(no), "{no}");
        }
    }

    #[test]
    fn a_filler_at_the_start_is_dropped() {
        assert_eq!(tidy("Uh, what time is it?"), "what time is it?");
        assert_eq!(tidy("So... um, open Chrome"), "open Chrome");
        for kept in ["Right click the file", "So what?", "Uh.", "", "Jadi biru"] {
            assert_eq!(tidy(kept), kept);
        }
    }

    #[test]
    fn off_in_any_form_sends_it_to_sleep_but_not_the_lights() {
        // The last five were said to it, and it stayed awake.
        for said in [
            "Just turn off yourself, Peter.",
            "Peter, off.",
            "Hey Peter of",
            "turn off",
            "you can switch off now",
            "Power off.",
            "Yeah, just turn yourself off, Peter.",
            "Turn off, bitte.",
            "turn off, bit.",
            "off.",
            "turn it off.",
            "just off turn off yourself",
            "yourself off",
        ] {
            assert!(is_farewell(said), "{said}");
        }
        for said in [
            "turn off the lights", "turn off the volume", "of", "shut down the computer", "Peter, turn off the music",
            "how can I turn you off",
        ] {
            assert!(!is_farewell(said), "{said}");
        }
    }

    #[test]
    fn wake_phrase_is_required() {
        assert_eq!(strip_wake("Hey, Power. Open Notepad."), Some("Open Notepad.".into()));
        assert_eq!(strip_wake("Okay Power"), Some(String::new()));
        assert_eq!(strip_wake("Hai Power, buka YouTube."), Some("buka YouTube.".into()));
        assert_eq!(strip_wake("Hello there."), Some(String::new()));
        assert_eq!(strip_wake("High power, buka YouTube."), Some("buka YouTube.".into()));
        assert_eq!(strip_wake("HeyPower, open YouTube."), Some("open YouTube.".into()));
        assert_eq!(strip_wake("Hello Power, open YouTube."), Some("open YouTube.".into()));
        for again in ["Hello, hello.", "Halo halo!", "Halopeter.", "Hello, hello, Peter.", "Halo halo there"] {
            assert_eq!(strip_wake(again), Some(String::new()), "{again}");
        }
        assert_eq!(strip_wake("Halo halo Peter, buka YouTube."), Some("buka YouTube.".into()));
        for not in ["Ok ok.", "Halo halo semuanya", "hello hello, can you hear me"] {
            assert_eq!(strip_wake(not), None, "{not}");
        }
        assert!(is_unfinished("tutup tab satu sama"));
        for faint in ["Di Power.", "Nih Power!", "Kepower."] {
            assert_eq!(strip_wake(faint), Some(String::new()), "{faint}");
        }
        for other in [
            "Di power bank saya", "Ke Power Rangers", "The power.", "the power is out", "Power off the computer", "hey there",
            "hey powerful friend", "",
        ] {
            assert_eq!(strip_wake(other), None, "{other}");
        }
    }

    #[test]
    fn silence_fillers_are_not_requests() {
        for noise in ["[BLANK_AUDIO]", "(upbeat music)", "Thank you.", "Bye.", " . "] {
            assert!(is_noise(noise), "{noise}");
        }
        assert!(!is_noise("yes"));
        assert!(!is_noise("open my files"));
    }

    #[test]
    fn stop_interrupts_but_powers_own_words_do_not() {
        assert_eq!(cut_in("Stop.", "Your computer is fine."), Some(Cut::Stop));
        assert_eq!(cut_in("is fine hey, Power", "Your computer is fine."), Some(Cut::Wake));
        assert_eq!(cut_in("the bus stop", "Turn left at the bus stop."), None);
        assert_eq!(cut_in("your computer is fine", "Your computer is fine."), None);
        assert_eq!(after_wake("is fine. Hey Power, open Chrome."), Some("open Chrome.".into()));
        assert!(is_only_stop("Stop. Stop."));
        assert_eq!(cut_in("Berhenti.", "Kondisi komputer Tuan baik."), Some(Cut::Stop));
        assert!(is_only_stop("Berhenti."));
        assert_eq!(cut_in("Microsoft's Windows Terminal app store", "It is the Windows Terminal app."), None);
        let said = "Happy to help with the Roblox Studio project, or the robot image.";
        assert_eq!(strip_echo("I'm happy to help with the Roblox Studio project. Show captions.", said), "Show captions.");
        assert_eq!(strip_echo("Open the Roblox Studio project.", said), "Open the Roblox Studio project.");
        assert_eq!(strip_echo("is fine. Open Chrome.", "Your computer is fine."), "Open Chrome.");
        assert!(!is_only_stop("stop the music"));
    }

    #[test]
    fn stray_characters_are_noise() {
        assert!(is_noise("\u{96f6}") && is_noise("...") && !is_noise("Stop."));
    }

    #[test]
    fn farewells_are_whole_sentences() {
        for text in [
            "Goodbye, Power.",
            "Bye, Power.",
            "Go to sleep",
            "Power, shut down.",
            "Sampai nanti, Power.",
            "Sudah. Selamat tinggal, Power.",
            "Terima kasih, sampai jumpa.",
            "Thank you, bye.",
            "Tolong matikan dirimu.",
            "Matikan saja.",
            "Tidur dulu, Power.",
            "Oke, kamu bisa istirahat sekarang.",
        ] {
            assert!(is_farewell(text), "{text}");
        }
        for text in [
            "shut down the computer", "say goodbye to him", "Sudah.", "Terima kasih, Power.", "sudah pergi", "matikan komputer",
            "matikan suaranya", "bisa tolong", "pergi ke YouTube",
        ] {
            assert!(!is_farewell(text), "{text}");
        }
    }

    #[test]
    fn a_dangling_word_means_more_is_coming() {
        for more in ["open Chrome and", "search for,", "I want to", "ganti ke warna"] {
            assert!(is_unfinished(more), "{more}");
        }
        for done in ["open Chrome.", "what time is it?", ""] {
            assert!(!is_unfinished(done), "{done}");
        }
    }

    #[test]
    fn peter_calls_without_a_greeting() {
        assert_eq!(strip_wake("Peter, open YouTube."), Some("open YouTube.".into()));
        assert_eq!(strip_wake("Peter?"), Some(String::new()));
        assert_eq!(strip_wake("Hey Peter, what time is it?"), Some("what time is it?".into()));
        assert_eq!(strip_wake("I talked to Peter yesterday"), None);
        assert!(is_farewell("Goodbye, Peter."));
    }

    #[test]
    fn mandarin_wakes_stops_and_says_goodbye() {
        assert_eq!(strip_wake("嘿，Power，打开记事本。"), Some("打开记事本".into()));
        assert_eq!(strip_wake("Hey Power打开记事本"), Some("打开记事本".into()));
        assert!(is_farewell("再见，Power。") && !is_farewell("跟他说再见吧"));
        assert!(is_only_stop("停！"));
    }
}
