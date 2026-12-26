use std::{thread, time::Duration};

use crate::{
    log,
    widget::{self, State},
};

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

    /// Speaks until done, or until `stop` says so. Returns true when it was cut off.
    pub fn say(&mut self, text: &str, mut stop: impl FnMut() -> bool) -> bool {
        log!("power> {text}");
        let Some(tts) = &mut self.0 else { return false };
        let before = widget::set(State::Speaking);
        if let Err(e) = tts.speak(text, true) {
            eprintln!("voice: {e}");
            widget::set(before);
            return false;
        }
        thread::sleep(Duration::from_millis(300));
        let mut cut = false;
        while !cut && tts.is_speaking().unwrap_or(false) {
            thread::sleep(Duration::from_millis(100));
            cut = stop();
        }
        if cut {
            let _ = tts.stop();
        } else {
            thread::sleep(Duration::from_millis(200)); // the room's echo
        }
        widget::set(before);
        cut
    }
}
