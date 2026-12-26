//! The hands-free loop: wake phrase, pauses, interruptions.

use std::time::{Duration, Instant};

use crate::{
    brain::{Brain, Host},
    ears::{self, Ears, Whisper},
    tools,
    voice::Voice,
    widget::{self, State},
};

/// Follow-ups need no wake phrase for this long after Power answers.
const FOLLOW_UP: Duration = Duration::from_secs(30);
/// How long to wait for the rest of a sentence that stops at "and", "to", a comma…
const CONTINUATION: Duration = Duration::from_secs(2);
/// "Hey Power" alone: the request often follows a breath later, so "Yes?" must not talk over it.
const AFTER_WAKE: Duration = Duration::from_millis(1500);
/// A noisy room must not postpone an answer for ever.
const MAX_JOINS: usize = 3;

struct Room {
    ears: Ears,
    whisper: Whisper,
    voice: Voice,
    interrupted: bool,
    may_join: bool,
}

impl Room {
    fn hear(&mut self, audio: &[f32]) -> Option<String> {
        let started = Instant::now();
        widget::set(State::Thinking);
        let text = self.whisper.transcribe(audio);
        widget::set(State::Idle);
        let text = text.map_err(|e| eprintln!("error: {e}")).ok()?;
        println!("  (transcribed in {:.1} s)", started.elapsed().as_secs_f32());
        (!ears::is_noise(&text)).then_some(text)
    }

    /// Say it, stopping if the owner says "stop" or "hey Power" over it.
    fn say(&mut self, text: &str) {
        let Self { ears, whisper, voice, interrupted, .. } = self;
        ears.flush();
        let mut checked = Instant::now();
        let mut cut = None;
        *interrupted = voice.say(text, || {
            ears.poll();
            if checked.elapsed() < Duration::from_millis(600) {
                return false;
            }
            checked = Instant::now();
            // shortcut: no echo cancellation, so only these two phrases interrupt; loud speakers can hide them.
            cut = ears.tail()
                .and_then(|audio| whisper.transcribe(&audio).ok())
                .and_then(|heard| ears::cut_in(&heard, text));
            cut.is_some()
        });
        if *interrupted {
            println!("(interrupted)");
        }
        // Only "hey Power" begins a new request worth keeping; after "stop" the buffer is mostly echo.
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
        println!("answer: {}", answer.as_deref().unwrap_or("(none)"));
        widget::set(State::Thinking);
        answer.is_some_and(|a| tools::is_yes(&ears::strip_wake(&a).unwrap_or(a)))
    }

    /// The owner carried on talking before Power did anything: answer the whole sentence instead.
    fn abandon(&mut self) -> bool {
        self.may_join && self.ears.resumed()
    }
}

pub fn run(brain: &mut Brain, ears: Ears) -> Result<(), String> {
    let mut room = Room { ears, whisper: Whisper::start()?, voice: Voice::new(), interrupted: false, may_join: true };
    widget::show(&crate::config::root().join("assets/character"));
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
        let interrupted = std::mem::take(&mut room.interrupted);

        let mut request = match (held.take(), heard) {
            (Some(first), Some(rest)) => format!("{first} {}", ears::strip_wake(&rest).unwrap_or(rest)),
            (Some(first), None) => first,
            (None, None) => continue,
            (None, Some(text)) => {
                let addressed = if interrupted { ears::after_wake(&text) } else { ears::strip_wake(&text) };
                match addressed {
                    Some(rest) => rest,
                    None if follow_until.is_some_and(|until| began < until) => text,
                    None => {
                        println!("ignored (no \"hey Power\"): {text}");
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

        if request.is_empty() {
            room.say("Yes?");
        } else {
            println!("you> {request}");
            let started = Instant::now();
            room.may_join = joins < MAX_JOINS;
            widget::set(State::Thinking);
            let reply = brain.ask(&request, &mut room);
            widget::set(State::Idle);
            println!("  (model took {:.1} s)", started.elapsed().as_secs_f32());
            match reply {
                Ok(Some(reply)) => room.say(&reply),
                Ok(None) => {
                    println!("  (you were still talking)");
                    held = Some(request);
                    joins += 1;
                    continue;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    room.say("Sorry, I could not reach my brain. Please try again.");
                }
            }
        }
        joins = 0;
        follow_until = Some(Instant::now() + FOLLOW_UP);
        widget::listen_for(FOLLOW_UP);
    }
}
