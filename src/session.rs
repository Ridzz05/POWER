//! The hands-free loop: wake phrase, pauses, interruptions.

use std::time::{Duration, Instant};

use crate::{
    brain::{Brain, Host},
    captions,
    ears::{self, Ears, Whisper},
    log, tools,
    voice::Voice,
    widget::{self, State},
};

/// Follow-ups need no wake phrase for this long after Dude answers.
const FOLLOW_UP: Duration = Duration::from_secs(30);
/// How long to wait for the rest of a sentence that stops at "and", "to", a comma…
const CONTINUATION: Duration = Duration::from_secs(2);
/// "Hey Dude" alone: the request often follows a breath later, so "Yes?" must not talk over it.
const AFTER_WAKE: Duration = Duration::from_millis(1500);
/// A noisy room must not postpone an answer for ever.
const MAX_JOINS: usize = 3;

struct Room {
    ears: Ears,
    whisper: Whisper,
    voice: Voice,
    /// What Dude was saying when it was cut off.
    interrupted: Option<String>,
    may_join: bool,
}

impl Room {
    fn hear(&mut self, audio: &[f32]) -> Option<String> {
        let started = Instant::now();
        widget::set(State::Thinking);
        let text = self.whisper.transcribe(audio);
        widget::set(State::Idle);
        let text = text.map_err(|e| log!("error: {e}")).ok()?;
        if widget::is_awake() {
            log!("  (transcribed in {:.1} s)", started.elapsed().as_secs_f32());
        }
        (!ears::is_noise(&text)).then_some(text)
    }

    /// Say it, stopping if the owner says "stop" or "hey Dude" over it.
    fn say(&mut self, text: &str) {
        let Self { ears, whisper, voice, interrupted, .. } = self;
        ears.flush();
        let mut checked = Instant::now();
        let mut cut = None;
        let cut_off = voice.say(text, || {
            ears.poll();
            if checked.elapsed() < Duration::from_millis(600) {
                return false;
            }
            checked = Instant::now();
            // shortcut: no echo cancellation; speech is told apart from Dude's own by its words,
            // so loud speakers can hide it.
            cut = ears.tail()
                .and_then(|audio| whisper.transcribe(&audio).ok())
                .and_then(|heard| {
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
        // "hey Dude" begins a new request worth keeping; after "stop" the buffer is mostly echo.
        match cut {
            Some(ears::Cut::Wake) => ears.restart_from_tail(),
            _ => ears.flush(),
        }
    }
}

impl Host for Room {
    fn confirm(&mut self, question: &str) -> bool {
        self.voice.say(&format!("{question} Say yes or no."), || false);
        self.ears.flush();
        widget::set(State::Listening);
        let deadline = Instant::now() + Duration::from_secs(15);
        let answer = self.ears.next(Some(deadline)).and_then(|a| self.hear(&a));
        log!("answer: {}", answer.as_deref().unwrap_or("(none)"));
        captions::you(answer.as_deref().unwrap_or_default());
        widget::set(State::Thinking);
        answer.is_some_and(|a| tools::is_yes(&ears::strip_wake(&a).unwrap_or(a)))
    }

    /// The owner carried on talking before Dude did anything: answer the whole sentence instead.
    fn abandon(&mut self) -> bool {
        self.may_join && self.ears.resumed()
    }
}

/// `asleep`: stay hidden until "hello there".
pub fn run(brain: &mut Brain, ears: Ears, asleep: bool) -> Result<(), String> {
    let mut room = Room { ears, whisper: Whisper::start()?, voice: Voice::new(), interrupted: None, may_join: true };
    widget::show();
    widget::awake(!asleep);
    brain.warm_up();
    let mut follow_until: Option<Instant> = None;
    // A request held back because the owner was still talking.
    let mut held: Option<String> = None;
    let mut joins = 0;

    loop {
        // With something held, wait only for speech that has already started.
        let audio = room.ears.next(held.as_ref().map(|_| Instant::now()));
        if audio.is_none() && held.is_none() {
            return Ok(()); // end of a recording
        }
        // Judged by when the sentence began, not when it was done.
        let length = audio.as_ref().map_or(0.0, |a| a.len() as f32 / ears::RATE as f32);
        let began = Instant::now() - Duration::from_secs_f32(length);
        let heard = audio.and_then(|a| room.hear(&a));
        if !widget::is_awake() {
            // Asleep, nothing but the wake phrase counts, and nothing else is written down.
            let Some(rest) = heard.as_deref().and_then(ears::strip_wake) else { continue };
            widget::awake(true);
            if rest.is_empty() {
                log!("(woken)");
                room.say("Hello there.");
                follow_until = Some(Instant::now() + FOLLOW_UP);
                widget::listen_for(FOLLOW_UP);
                continue;
            }
        }
        let interrupted = room.interrupted.take();

        let mut request = match (held.take(), heard) {
            (Some(first), Some(rest)) => format!("{first} {}", ears::strip_wake(&rest).unwrap_or(rest)),
            (Some(first), None) => first,
            (None, None) => continue,
            (None, Some(text)) => {
                // Talking over Dude is talking to Dude: no wake phrase needed.
                let addressed = match &interrupted {
                    Some(said) => Some(ears::after_wake(&text).unwrap_or_else(|| ears::strip_echo(&text, said))),
                    None => ears::strip_wake(&text),
                };
                match addressed {
                    Some(rest) => rest,
                    None if follow_until.is_some_and(|until| began < until) => text,
                    // While the orb is up, sending it away needs no wake phrase.
                    None if ears::is_farewell(&text) => text,
                    None => {
                        log!("ignored (no \"hey Dude\"): {text}");
                        continue;
                    }
                }
            }
        };

        let wait = if request.is_empty() {
            Some(AFTER_WAKE)
        } else {
            ears::is_unfinished(&request).then_some(CONTINUATION)
        };
        if let Some(wait) = wait {
            widget::set(State::Listening);
            if let Some(rest) = room.ears.next(Some(Instant::now() + wait)).and_then(|a| room.hear(&a)) {
                request = format!("{request} {rest}").trim().to_string();
            }
        }
        // "Stop" said when there is nothing left to stop.
        if ears::is_only_stop(&request) {
            follow_until = Some(Instant::now() + FOLLOW_UP);
            widget::listen_for(FOLLOW_UP);
            continue;
        }

        if ears::is_farewell(&request) {
            log!("you> {request}");
            captions::you(&request);
            room.say("Goodbye.");
            widget::awake(false);
            follow_until = None;
            continue;
        }

        if request.is_empty() {
            room.say("Yes?");
        } else if let Some(done) = {
            log!("you> {request}");
            captions::you(&request);
            widget::set(State::Thinking);
            let done = brain.instant(&request, &mut room);
            widget::set(State::Idle);
            done
        } {
            // Mostly silent on success: the screen shows it, and you can give the next command at once.
            match done {
                Ok(Some(said)) => room.say(&said),
                Ok(None) => {}
                Err(why) => room.say(&why),
            }
        } else {
            let started = Instant::now();
            room.may_join = joins < MAX_JOINS;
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
                    room.say("Sorry, I could not reach my brain. Please try again.");
                }
            }
        }
        joins = 0;
        follow_until = Some(Instant::now() + FOLLOW_UP);
        widget::listen_for(FOLLOW_UP);
    }
}
