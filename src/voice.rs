use std::{thread, time::Duration};

use crate::widget::{self, State};

/// Windows' built-in English voice. Without one, replies are only printed.
pub struct Voice(Option<tts::Tts>);

impl Voice {
    pub fn new() -> Self {
        let engine = tts::Tts::default().map(|mut tts| {
            if let Ok(voices) = tts.voices() {
                if let Some(english) = voices.iter().find(|v| v.language().to_string().starts_with("en")) {
                    let _ = tts.set_voice(english);
                }
            }
            tts
        });
        Self(engine.map_err(|e| eprintln!("no voice: {e}")).ok())
    }

    /// Returns once the sentence has been spoken, so the caller can then ignore the echo.
    pub fn say(&mut self, text: &str) {
        println!("power> {text}");
        let Some(tts) = &mut self.0 else { return };
        let before = widget::set(State::Speaking);
        if let Err(e) = tts.speak(text, true) {
            eprintln!("voice: {e}");
            widget::set(before);
            return;
        }
        // shortcut: you cannot talk over Power; interrupting needs echo cancellation.
        thread::sleep(Duration::from_millis(400));
        while tts.is_speaking().unwrap_or(false) {
            thread::sleep(Duration::from_millis(100));
        }
        widget::set(before);
        thread::sleep(Duration::from_millis(300)); // the room's echo
    }
}
