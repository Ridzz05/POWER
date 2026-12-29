//! The hands-free loop: wake phrase, pauses, interruptions.

use std::time::{Duration, Instant};

use crate::{
    brain::{bypass_wanted, Brain, Host},
    ears::{self, Ears, Turn, Whisper},
    lang, log, phone, reminders, tools,
    voice::Voice,
    widget::{self, State},
};

/// How long follow-ups need no wake phrase after Power answers: what was last said, else `POWER_FOLLOW_UP`, else
/// 30 s. In a room where others talk, a short one stops Power answering them; 0 asks for "hey Power" every time.
fn follow_up() -> Duration {
    let env = || std::env::var("POWER_FOLLOW_UP").ok().and_then(|v| v.trim().parse().ok());
    let seconds = widget::look().follow_up.or_else(env);
    Duration::from_secs(seconds.unwrap_or(30))
}
/// Switching the phone's microphone back on is meant: at least this long to carry on without the name.
const RESUME: Duration = Duration::from_secs(30);
/// How long to wait for the rest of a sentence that stops at "and", "to", a comma, or sounds unfinished.
const CONTINUATION: Duration = Duration::from_secs(2);
/// "Hey Power" alone: the request often follows a breath later, so "Yes, sir?" must not talk over it.
const AFTER_WAKE: Duration = Duration::from_millis(1500);
/// How often to look for something to say unasked.
const TICK: Duration = Duration::from_secs(1);
/// A noisy room must not postpone an answer for ever.
const MAX_JOINS: usize = 2;

struct Room {
    ears: Ears,
    whisper: Whisper,
    turn: Option<Turn>,
    voice: Voice,
    /// What Power was saying when it was cut off.
    interrupted: Option<String>,
    may_join: bool,
    /// How much of what was said during the task has been checked for "stop", and whether it was there.
    checked: usize,
    stop: bool,
    /// The last thing heard was in Indonesian.
    indonesian: bool,
    /// Bypass mode was asked for instead of a yes or no.
    bypass: bool,
}

impl Room {
    /// `detect`: it may be in either language; an answer is in the language of the question.
    fn hear(&mut self, audio: &[f32], detect: bool) -> Option<String> {
        let started = Instant::now();
        let text = self.whisper.transcribe(audio, detect);
        let (text, indonesian) = text.map_err(|e| log!("error: {e}")).ok()?;
        self.indonesian = indonesian;
        if widget::is_awake() {
            log!("  (transcribed in {:.1} s)", started.elapsed().as_secs_f32());
        }
        let text = ears::untagged(&text);
        (!ears::is_noise(&text)).then_some(text)
    }

    /// Say it, stopping if the owner says "stop" or "hey Power" over it.
    fn say(&mut self, text: &str) {
        let Self { ears, whisper, voice, interrupted, .. } = self;
        ears.flush();
        let mut checked = Instant::now();
        let mut cut = None;
        let cut_off = voice.say(text, || {
            ears.poll();
            if ears.has_key() {
                return true;
            }
            if checked.elapsed() < Duration::from_millis(600) {
                return false;
            }
            checked = Instant::now();
            // shortcut: Windows takes Power's voice out of the microphone only where its driver can (most laptop arrays);
            // elsewhere speech is told apart by its words, so loud speakers can hide it.
            cut = ears.tail().and_then(|audio| whisper.transcribe(&audio, false).ok()).and_then(|(heard, _)| {
                let cut = ears::cut_in(&heard, text);
                if cut.is_some() {
                    log!("(heard over the reply: {heard})");
                }
                cut
            });
            cut.is_some()
        });
        *interrupted = cut_off.then(|| text.to_string());
        if cut_off {
            log!("(interrupted)");
        }
        // "hey Power" begins a new request worth keeping; after "stop" the buffer is mostly echo.
        match cut {
            Some(ears::Cut::Wake) => ears.restart_from_tail(),
            _ => ears.flush(),
        }
    }
}

impl Host for Room {
    fn confirm(&mut self, question: &str) -> bool {
        self.voice.say(&format!("{question} {}", lang::say("Say yes or no.", "Ya atau tidak?", "请说“是”或者“不是”。")), || false);
        self.ears.flush();
        widget::set(State::Listening);
        let deadline = Instant::now() + Duration::from_secs(15);
        let answer = self.ears.next(Some(deadline)).and_then(|a| self.hear(&a, false));
        log!("answer: {}", answer.as_deref().unwrap_or("(none)"));
        self.stop |= answer.as_deref().is_some_and(ears::is_stop_order);
        self.checked = 0;
        widget::set(State::Thinking);
        if answer.as_deref().is_some_and(|a| bypass_wanted(a) == Some(true)) {
            self.bypass = true;
            self.voice.say(
                lang::say(
                    "Bypass mode is on for ten minutes, sir.",
                    "Mode bypass aktif selama 10 menit, Tuan.",
                    "免确认模式已开启十分钟，先生。",
                ),
                || false,
            );
            self.ears.flush();
            return true;
        }
        answer.is_some_and(|a| tools::is_yes(&ears::strip_wake(&a).unwrap_or(a)))
    }

    /// The owner carried on talking before Power did anything: answer the whole sentence instead.
    fn took_bypass(&mut self) -> bool {
        std::mem::take(&mut self.bypass)
    }

    fn abandon(&mut self) -> bool {
        !self.stopped() && self.may_join && self.ears.resumed()
    }

    fn hold_on(&mut self) {
        self.voice.say(lang::say("One moment, sir.", "Sebentar, Tuan, saya cari dulu.", "请稍等，先生。"), || false);
        self.ears.flush();
        self.checked = 0;
    }

    fn stopped(&mut self) -> bool {
        for audio in self.ears.since(&mut self.checked) {
            if self.hear(&audio, false).is_some_and(|said| ears::is_stop_order(&said)) {
                log!("(told to stop)");
                self.stop = true;
                self.ears.flush();
                break;
            }
        }
        self.stop
    }
}

fn greeting() -> String {
    let hour = log::now().wHour;
    if lang::indonesian() {
        let part = match hour {
            4..11 => "pagi",
            11..15 => "siang",
            15..18 => "sore",
            _ => "malam",
        };
        format!("Selamat {part}, Tuan. Power siap membantu.")
    } else {
        let part = match hour {
            5..12 => "morning",
            12..18 => "afternoon",
            _ => "evening",
        };
        format!("Good {part}, sir. Power is online and at your service.")
    }
}

/// `asleep`: stay hidden until the wake phrase.
pub fn run(brain: &mut Brain, ears: Ears, asleep: bool) -> Result<(), String> {
    let mut room = Room {
        ears,
        whisper: Whisper::start()?,
        turn: Turn::load(),
        voice: Voice::new(),
        interrupted: None,
        may_join: true,
        checked: 0,
        stop: false,
        indonesian: false,
        bypass: false,
    };
    if room.ears.is_live() {
        ears::watch_key();
    }
    widget::show();
    widget::awake(!asleep);
    if asleep {
        room.voice.rest();
    } else {
        room.say(&greeting());
    }
    let mut follow_until: Option<Instant> = None;
    // A request held back because the owner was still talking.
    let mut held: Option<String> = None;
    let mut joins = 0;
    let mut battery_warned = 100;

    loop {
        if held.is_none() {
            let mut news = reminders::due();
            let language = lang::other();
            news.extend(reminders::low_battery(reminders::battery(), &mut battery_warned).map(|said| (said, language)));
            if !news.is_empty() {
                // Asleep, it appears for this only.
                let awake = widget::is_awake();
                widget::awake(true);
                widget::heard("");
                for (said, indonesian) in news {
                    lang::set(indonesian);
                    brain.said(&said);
                    room.say(&said);
                }
                lang::set(language);
                widget::awake(awake);
                if !awake {
                    room.voice.rest();
                } else {
                    follow_until = Some(Instant::now() + follow_up());
                    widget::listen_for(follow_up());
                }
            }
        }
        // With something held, wait only for speech that has already started.
        let audio = room.ears.next(Some(Instant::now() + if held.is_some() { Duration::ZERO } else { TICK }));
        // `POWER_FOLLOW_UP=0` still asks for the name every time.
        if phone::unmuted() && widget::is_awake() && !follow_up().is_zero() {
            let window = follow_up().max(RESUME);
            follow_until = Some(Instant::now() + window);
            widget::listen_for(window);
        }
        if audio.is_none() && held.is_none() {
            if room.ears.is_live() {
                continue;
            }
            return Ok(()); // end of a recording
        }
        let by_key = room.ears.by_key;
        // Judged by when the sentence began, not when it was done.
        let length = audio.as_ref().map_or(0.0, |a| a.len() as f32 / ears::RATE as f32);
        let began = Instant::now() - Duration::from_secs_f32(length);
        let heard = audio.as_ref().and_then(|a| room.hear(a, true));
        if !widget::is_awake() {
            // Asleep, nothing but the wake phrase or the talk key counts, and nothing else is written down.
            if !(by_key && heard.is_some()) && heard.as_deref().and_then(ears::strip_wake).is_none() {
                continue;
            }
            widget::awake(true);
            brain.warm_up();
            room.voice.wake();
            log!("(woken)");
        }
        let interrupted = room.interrupted.take();

        let mut request = match (held.take(), heard) {
            (Some(first), Some(rest)) => format!("{first} {}", ears::strip_wake(&rest).unwrap_or(rest)),
            (Some(first), None) => first,
            (None, None) => continue,
            (None, Some(text)) => {
                // Talking over Power is talking to Power: no wake phrase needed.
                let addressed = match &interrupted {
                    Some(said) => Some(ears::after_wake(&text).unwrap_or_else(|| ears::strip_echo(&text, said))),
                    None => ears::strip_wake(&text),
                };
                match addressed {
                    Some(rest) => rest,
                    None if by_key => text,
                    None if follow_until.is_some_and(|until| began < until) => text,
                    // While the hologram is up, sending it away needs no wake phrase.
                    None if ears::is_farewell(&text) => text,
                    None => {
                        // On screen only: other people's talk does not belong in the log file, unless the owner wants it there.
                        let ignored = format!("ignored (no \"hey Power\"): {text}");
                        if keeps_ignored(std::env::var("POWER_LOG_IGNORED").ok().as_deref()) {
                            log!("{ignored}");
                        } else {
                            println!("{ignored}");
                        }
                        continue;
                    }
                }
            }
        };

        let mut latest = audio;
        for _ in 0..=MAX_JOINS {
            let sounds_unfinished = |a: &Vec<f32>| room.turn.as_mut().is_some_and(|turn| turn.is_unfinished(a));
            let wait = if request.is_empty() {
                AFTER_WAKE
            } else if room.ears.by_key {
                break; // letting go of the key ends the sentence
            } else if ears::is_unfinished(&request) || latest.as_ref().is_some_and(sounds_unfinished) {
                CONTINUATION
            } else {
                break;
            };
            widget::set(State::Listening);
            latest = room.ears.next(Some(Instant::now() + wait));
            let rest = latest.as_ref().and_then(|a| room.hear(a, true));
            widget::set(State::Idle);
            let Some(rest) = rest else { break };
            log!("  (waited for the rest)");
            request = format!("{request} {rest}").trim().to_string();
        }
        request = ears::tidy(&request);
        // "Stop" said when there is nothing left to stop.
        if ears::is_only_stop(&request) {
            follow_until = Some(Instant::now() + follow_up());
            widget::listen_for(follow_up());
            continue;
        }

        lang::follow(&request, Some(room.indonesian));
        if ears::is_farewell(&request) {
            log!("you> {request}");
            widget::heard(&request);
            room.say(lang::say("Goodbye, sir.", "Sampai nanti, Tuan.", "再见，先生。"));
            widget::awake(false);
            brain.rest();
            room.voice.rest();
            follow_until = None;
            continue;
        }

        if request.is_empty() {
            // Only the name was said: answer in the language it was called in.
            lang::set(room.indonesian);
            widget::heard("");
            room.say(lang::say("Yes, sir?", "Ya, Tuan?", "先生，请讲。"));
        } else if let Some(done) = {
            log!("you> {request}");
            widget::heard(&request);
            widget::set(State::Thinking);
            let done = brain.instant(&request, &mut room);
            widget::set(State::Idle);
            done
        } {
            // Said nothing on success: the screen shows it, and you can give the next command at once.
            if let Err(why) = done {
                room.say(&why);
            }
        } else {
            let started = Instant::now();
            room.may_join = joins < MAX_JOINS;
            (room.checked, room.stop) = (0, false);
            widget::set(State::Thinking);
            let reply = brain.ask(&request, &mut room);
            widget::set(State::Idle);
            log!("  (model took {:.1} s)", started.elapsed().as_secs_f32());
            match reply {
                Ok(Some(reply)) => room.say(&reply),
                Ok(None) => {
                    log!("  (you were still talking)");
                    held = Some(request);
                    joins += 1;
                    continue;
                }
                Err(e) => {
                    log!("error: {e}");
                    room.say(lang::say(
                        "My apologies, sir. I cannot reach the language model. Please try again.",
                        "Maaf, Tuan, model bahasanya tidak bisa saya hubungi. Coba sebentar lagi.",
                        "抱歉，先生，我连接不上语言模型，请稍后再试。",
                    ));
                }
            }
        }
        joins = 0;
        follow_until = Some(Instant::now() + follow_up());
        widget::listen_for(follow_up());
    }
}

/// Only a plain yes in `.env` keeps what was said to others.
fn keeps_ignored(setting: Option<&str>) -> bool {
    matches!(setting.map(str::trim), Some("1" | "on" | "yes" | "true"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn talk_to_others_is_kept_only_when_asked_for() {
        assert!(keeps_ignored(Some("1")) && keeps_ignored(Some("on")));
        assert!(!keeps_ignored(None) && !keeps_ignored(Some("")) && !keeps_ignored(Some("0")) && !keeps_ignored(Some("off")));
    }
}
