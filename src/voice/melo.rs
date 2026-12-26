//! Melo's voice for Mandarin, made inside this program; it also says the English words in a sentence.

use std::{path::Path, sync::Weak};

use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsModelConfig, OfflineTtsVitsModelConfig};

use super::{playback::SharedClip, supertonic};

pub fn load() -> Result<OfflineTts, String> {
    let local = std::env::var("LOCALAPPDATA").map_err(|_| "LOCALAPPDATA is not set")?;
    let dir = Path::new(&local).join(r"power-voice\vits-melo-tts-zh_en");
    let file = |name: &str| {
        let path = dir.join(name);
        path.is_file().then(|| path.display().to_string()).ok_or(format!("{} is missing", path.display()))
    };
    let vits = OfflineTtsVitsModelConfig {
        model: Some(file("model.onnx")?),
        lexicon: Some(file("lexicon.txt")?),
        tokens: Some(file("tokens.txt")?),
        dict_dir: dir.join("dict").is_dir().then(|| dir.join("dict").display().to_string()),
        ..Default::default()
    };
    // How numbers, dates and telephone numbers are read in Chinese.
    let rules: Vec<String> = ["date.fst", "number.fst", "phone.fst"].iter().filter_map(|name| file(name).ok()).collect();
    let model = OfflineTtsModelConfig { vits, num_threads: 2, ..Default::default() };
    OfflineTts::create(&OfflineTtsConfig { model, rule_fsts: Some(rules.join(",")), ..Default::default() })
        .ok_or("the Mandarin voice model could not be loaded".into())
}

/// Speaks into the clip sentence by sentence, and gives up once nobody holds it any more.
pub fn fill(tts: &OfflineTts, text: &str, clip: &Weak<SharedClip>) {
    let text = text.replace('\0', " ");
    let mut failed = None;
    for part in supertonic::parts(&text) {
        if clip.strong_count() == 0 {
            return;
        }
        let made = tts.generate_with_config(part, &GenerationConfig::default(), None::<fn(&[f32], f32) -> bool>);
        let Some(clip) = clip.upgrade() else { return };
        let mut clip = clip.lock().unwrap();
        match made {
            Some(audio) => {
                clip.samples.extend(audio.samples());
                clip.started = true;
            }
            None => failed = Some("Melo made no sound".into()),
        }
    }
    if let Some(clip) = clip.upgrade() {
        let mut clip = clip.lock().unwrap();
        clip.failed = failed;
        clip.done = true;
    }
}
