//! Power's voice, made on this PC and streamed: Supertonic, else Pocket TTS, else Windows' own.
//! With `POWER_VOICE` set, English stays with that Pocket voice and Supertonic speaks Indonesian only.

mod melo;
mod playback;
mod pocket;
mod supertonic;

use std::{sync::Arc, thread, time::Duration};

use sherpa_onnx::OfflineTts;

use self::{playback::play, pocket::Pocket};
use crate::{
    lang, log,
    widget::{self, State},
};

pub struct Voice {
    supertonic: Option<Arc<OfflineTts>>,
    /// Supertonic was unloaded, and what is loading it again.
    rested: bool,
    loading: Option<thread::JoinHandle<Result<OfflineTts, String>>>,
    pocket: Option<Pocket>,
    // shortcut: stays loaded while asleep, about 200 MB; unload it like Supertonic if memory gets tight.
    mandarin: Option<Arc<OfflineTts>>,
    windows: Option<tts::Tts>,
}

impl Voice {
    pub fn new() -> Self {
        let supertonic = supertonic::load().map_err(|e| log!("no Supertonic voice, trying Pocket TTS: {e}")).ok().map(Arc::new);
        let chosen = std::env::var("POWER_VOICE").is_ok_and(|v| !v.trim().is_empty());
        let pocket = (supertonic.is_none() || chosen)
            .then(|| Pocket::start().map_err(|e| log!("no Pocket TTS voice: {e}")).ok())
            .flatten();
        let windows = tts::Tts::default().map(|mut tts| {
            if let Ok(voices) = tts.voices() {
                if let Some(english) = voices.iter().find(|v| v.language().to_string().starts_with("en")) {
                    let _ = tts.set_voice(english);
                }
            }
            tts
        });
        let mandarin =
            lang::chinese_enabled().then(|| melo::load().map_err(|e| log!("no Mandarin voice: {e}")).ok().map(Arc::new)).flatten();
        Self {
            supertonic,
            rested: false,
            loading: None,
            pocket,
            mandarin,
            windows: windows.map_err(|e| eprintln!("no Windows voice: {e}")).ok(),
        }
    }

    /// Asleep: the voice model leaves the memory.
    pub fn rest(&mut self) {
        self.ready();
        self.rested = self.supertonic.take().is_some();
    }

    /// Load it again in the background; whoever speaks first waits for it.
    pub fn wake(&mut self) {
        if std::mem::take(&mut self.rested) {
            self.loading = Some(thread::spawn(supertonic::load));
        }
    }

    fn ready(&mut self) {
        if let Some(loading) = self.loading.take() {
            let loaded = loading.join().unwrap_or_else(|_| Err("it stopped while loading".into()));
            self.supertonic = loaded.map_err(|e| log!("no Supertonic voice: {e}")).ok().map(Arc::new);
        }
    }

    /// Speaks until done, or until `stop` says so. Returns true when it was cut off.
    pub fn say(&mut self, text: &str, mut stop: impl FnMut() -> bool) -> bool {
        log!("power> {text}");
        widget::saying(text);
        self.wake();
        self.ready();
        // Its server may have died since the last reply. When it does not come back, the Windows voice takes over.
        if self.pocket.as_mut().is_some_and(|p| !p.is_running()) {
            log!("Pocket TTS stopped; starting it again");
            self.pocket = None; // frees its port
            self.pocket = Pocket::start().map_err(|e| log!("no Pocket TTS voice: {e}")).ok();
        }
        let before = widget::set(State::Speaking);
        let mandarin = self.mandarin.as_ref().filter(|_| lang::has_han(text));
        let spoken = match (&self.supertonic, &self.pocket) {
            _ if mandarin.is_some() => mandarin.map(|tts| {
                let (tts, text, rate) = (tts.clone(), text.to_string(), f64::from(tts.sample_rate()));
                play(&mut stop, rate, move |clip| {
                    let weak = Arc::downgrade(&clip);
                    drop(clip); // so that being cut off ends the work
                    melo::fill(&tts, &text, &weak);
                })
            }),
            (Some(tts), pocket) if lang::indonesian() || pocket.is_none() => {
                let (tts, text) = (tts.clone(), text.to_string());
                Some(play(&mut stop, supertonic::RATE, move |clip| {
                    let weak = Arc::downgrade(&clip);
                    drop(clip); // so that being cut off ends the work
                    supertonic::fill(&tts, &text, &weak);
                }))
            }
            (_, Some(p)) => Some(p.play(text, &mut stop)),
            _ => None,
        };
        let spoken = spoken.and_then(|s| s.map_err(|e| log!("local voice failed: {e}")).ok());
        let cut = spoken.unwrap_or_else(|| self.say_windows(text, stop));
        widget::said(cut);
        widget::set(before);
        cut
    }

    fn say_windows(&mut self, text: &str, mut stop: impl FnMut() -> bool) -> bool {
        let Some(tts) = &mut self.windows else { return false };
        if let Err(e) = tts.speak(text, true) {
            eprintln!("voice: {e}");
            return false;
        }
        widget::sounding();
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
        cut
    }
}
