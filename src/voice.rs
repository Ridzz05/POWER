use std::{
    collections::VecDeque,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig, OfflineTtsModelConfig};

use crate::{
    log,
    widget::{self, State},
};

/// "bm_george", a calm British man, among Kokoro's voices.
const SPEAKER: i32 = 26;

/// Kokoro's British voice, else Windows' built-in English one. Without either, replies are only printed.
pub struct Voice {
    british: Option<Arc<OfflineTts>>,
    windows: Option<tts::Tts>,
}

/// Speech on its way to the loudspeaker, filled while it is being played.
#[derive(Default)]
struct Speech {
    waiting: Mutex<VecDeque<f32>>,
    complete: AtomicBool,
    cancelled: AtomicBool,
}

impl Voice {
    pub fn new() -> Self {
        let british = british().map_err(|e| eprintln!("no British voice: {e}; using Windows' own")).ok();
        let windows = if british.is_some() { None } else { windows() };
        Self { british: british.map(Arc::new), windows }
    }

    /// Speaks until done, or until `stop` says so. Returns true when it was cut off.
    pub fn say(&mut self, text: &str, mut stop: impl FnMut() -> bool) -> bool {
        log!("power> {text}");
        widget::saying(text);
        let before = widget::set(State::Speaking);
        let cut = match (&self.british, &mut self.windows) {
            (Some(tts), _) => speak(tts.clone(), text, &mut stop),
            (None, Some(tts)) => speak_windows(tts, text, &mut stop),
            (None, None) => Ok(false),
        };
        let cut = cut.unwrap_or_else(|e| {
            eprintln!("voice: {e}");
            false
        });
        if !cut {
            thread::sleep(Duration::from_millis(200)); // the room's echo
        }
        widget::set(before);
        cut
    }
}

fn british() -> Result<OfflineTts, String> {
    let local = std::env::var("LOCALAPPDATA").map_err(|_| "LOCALAPPDATA is not set")?;
    let dir = Path::new(&local).join(r"power-voice\kokoro-multi-lang-v1_0");
    let file = |name: &str| {
        let path = dir.join(name);
        path.is_file().then(|| Some(path.display().to_string())).ok_or(format!("{} is missing", path.display()))
    };
    let kokoro = OfflineTtsKokoroModelConfig {
        model: file("model.onnx")?,
        voices: file("voices.bin")?,
        tokens: file("tokens.txt")?,
        lexicon: file("lexicon-gb-en.txt")?,
        // Pronounces what the lexicon lacks: numbers, names, abbreviations.
        data_dir: Some(dir.join("espeak-ng-data").display().to_string()),
        ..Default::default()
    };
    let model = OfflineTtsModelConfig { kokoro, num_threads: 4, ..Default::default() };
    // One sentence at a time, so the first is heard while the next is still being made.
    let config = OfflineTtsConfig { model, max_num_sentences: 1, ..Default::default() };
    let tts = OfflineTts::create(&config).ok_or("the voice model could not be loaded")?;
    // The first sentence is made several times slower than the rest, so it is one nobody hears.
    tts.generate_with_config("Ready.", &GenerationConfig { sid: SPEAKER, ..Default::default() }, None::<fn(&[f32], f32) -> bool>);
    Ok(tts)
}

fn speak(tts: Arc<OfflineTts>, text: &str, stop: &mut dyn FnMut() -> bool) -> Result<bool, String> {
    let speech = Arc::new(Speech::default());
    let playing = speech.clone();
    let config = cpal::StreamConfig { channels: 1, sample_rate: tts.sample_rate() as u32, buffer_size: cpal::BufferSize::Default };
    let stream = cpal::default_host()
        .default_output_device()
        .ok_or("no loudspeaker found")?
        .build_output_stream(
            config,
            move |out: &mut [f32], _: &_| {
                let mut waiting = playing.waiting.lock().unwrap();
                out.fill_with(|| waiting.pop_front().unwrap_or(0.0));
                drop(waiting);
                widget::sound(out);
            },
            |e| eprintln!("loudspeaker: {e}"),
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;

    let (making, text) = (speech.clone(), text.replace('\0', " "));
    thread::spawn(move || {
        let sink = making.clone();
        let config = GenerationConfig { sid: SPEAKER, ..Default::default() };
        let made = tts.generate_with_config(&text, &config, Some(move |samples: &[f32], _: f32| {
            sink.waiting.lock().unwrap().extend(samples);
            !sink.cancelled.load(Ordering::Relaxed)
        }));
        if made.is_none() {
            eprintln!("voice: nothing could be made of {text:?}");
        }
        making.complete.store(true, Ordering::Release);
    });
    loop {
        thread::sleep(Duration::from_millis(100));
        if speech.complete.load(Ordering::Acquire) && speech.waiting.lock().unwrap().is_empty() {
            return Ok(false);
        }
        if stop() {
            speech.cancelled.store(true, Ordering::Relaxed);
            return Ok(true);
        }
    }
}

fn windows() -> Option<tts::Tts> {
    let engine = tts::Tts::default().map(|mut tts| {
        if let Ok(voices) = tts.voices() {
            if let Some(english) = voices.iter().find(|v| v.language().to_string().starts_with("en")) {
                let _ = tts.set_voice(english);
            }
        }
        tts
    });
    engine.map_err(|e| eprintln!("no voice: {e}")).ok()
}

fn speak_windows(tts: &mut tts::Tts, text: &str, stop: &mut dyn FnMut() -> bool) -> Result<bool, String> {
    tts.speak(text, true).map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(300));
    while tts.is_speaking().unwrap_or(false) {
        thread::sleep(Duration::from_millis(100));
        if stop() {
            let _ = tts.stop();
            return Ok(true);
        }
    }
    Ok(false)
}
