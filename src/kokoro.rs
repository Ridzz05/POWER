//! Kokoro's British voice, made inside this program.

use std::{path::Path, sync::Weak};

use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig, OfflineTtsModelConfig};

use crate::voice::SharedClip;

/// "bm_george", a calm British man.
const SPEAKER: i32 = 26;

pub fn load() -> Result<OfflineTts, String> {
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

/// Speaks into the clip, and gives up once nobody holds it any more.
pub fn fill(tts: &OfflineTts, text: &str, clip: &Weak<SharedClip>) {
    let sink = clip.clone();
    let config = GenerationConfig { sid: SPEAKER, ..Default::default() };
    let made = tts.generate_with_config(&text.replace('\0', " "), &config, Some(move |samples: &[f32], _: f32| {
        let Some(clip) = sink.upgrade() else { return false };
        let mut clip = clip.lock().unwrap();
        clip.samples.extend(samples);
        clip.started = true;
        true
    }));
    if let Some(clip) = clip.upgrade() {
        let mut clip = clip.lock().unwrap();
        clip.failed = made.is_none().then(|| "Kokoro made no sound".into());
        clip.done = true;
    }
}
