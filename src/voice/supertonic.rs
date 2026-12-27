//! Supertonic's voice, made inside this program: one calm man for both English and Indonesian.

use std::{collections::HashMap, path::Path, sync::Weak};

use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsModelConfig, OfflineTtsSupertonicModelConfig};

use super::playback::SharedClip;
use crate::lang;

pub const RATE: f64 = 44_100.0;
/// The deepest of its five men, and the clearest in both languages.
const SPEAKER: i32 = 6;
/// Refinement passes: the model's default takes about twice as long before anything is heard.
const STEPS: i32 = 3;
/// The first part may end at a comma once it is this long, so that a long sentence starts at once.
const OPENING: usize = 15;

pub fn load() -> Result<OfflineTts, String> {
    let local = std::env::var("LOCALAPPDATA").map_err(|_| "LOCALAPPDATA is not set")?;
    let dir = Path::new(&local).join(r"power-voice\sherpa-onnx-supertonic-3-tts-int8-2026-05-11");
    let file = |name: &str| {
        let path = dir.join(name);
        path.is_file().then(|| Some(path.display().to_string())).ok_or(format!("{} is missing", path.display()))
    };
    let supertonic = OfflineTtsSupertonicModelConfig {
        duration_predictor: file("duration_predictor.int8.onnx")?,
        text_encoder: file("text_encoder.int8.onnx")?,
        vector_estimator: file("vector_estimator.int8.onnx")?,
        vocoder: file("vocoder.int8.onnx")?,
        tts_json: file("tts.json")?,
        unicode_indexer: file("unicode_indexer.bin")?,
        voice_style: file("voice.bin")?,
    };
    let model = OfflineTtsModelConfig { supertonic, num_threads: 2, ..Default::default() };
    let tts = OfflineTts::create(&OfflineTtsConfig { model, ..Default::default() }).ok_or("the voice model could not be loaded")?;
    // The first sentence is made more slowly than the rest, so it is one nobody hears.
    say(&tts, "Ready.");
    Ok(tts)
}

fn say(tts: &OfflineTts, text: &str) -> Option<Vec<f32>> {
    let extra = HashMap::from([("lang".into(), lang::pick("en", "id").into())]);
    let config = GenerationConfig { sid: SPEAKER, num_steps: STEPS, extra: Some(extra), ..Default::default() };
    tts.generate_with_config(text, &config, None::<fn(&[f32], f32) -> bool>).map(|a| trim(a.samples()).to_vec())
}

/// Every part comes with half a second of silence at both ends: heard as a delay, and as gaps between sentences.
fn trim(samples: &[f32]) -> &[f32] {
    let loud = samples.iter().fold(0.0f32, |most, s| most.max(s.abs())) * 0.02;
    let keep = |seconds: f64| (RATE * seconds) as usize;
    let first = samples.iter().position(|s| s.abs() > loud).unwrap_or(0);
    let last = samples.iter().rposition(|s| s.abs() > loud).unwrap_or(0);
    &samples[first.saturating_sub(keep(0.03))..(last + keep(0.25)).min(samples.len())]
}

/// Speaks into the clip part by part, and gives up once nobody holds it any more.
pub fn fill(tts: &OfflineTts, text: &str, clip: &Weak<SharedClip>) {
    let text = text.replace('\0', " ");
    let text = if lang::indonesian() { lang::read_out(&text) } else { text };
    let mut failed = None;
    for part in parts(&text) {
        if clip.strong_count() == 0 {
            return;
        }
        let made = say(tts, part);
        let Some(clip) = clip.upgrade() else { return };
        let mut clip = clip.lock().unwrap();
        match made {
            Some(samples) => {
                clip.samples.extend(samples);
                clip.started = true;
            }
            None => failed = Some("Supertonic made no sound".into()),
        }
    }
    if let Some(clip) = clip.upgrade() {
        let mut clip = clip.lock().unwrap();
        clip.failed = failed;
        clip.done = true;
    }
}

/// Sentences: each is heard while the next is still being made.
pub fn parts(text: &str) -> Vec<&str> {
    let (mut parts, mut start) = (Vec::new(), 0);
    for (i, c) in text.char_indices() {
        let next = i + c.len_utf8();
        let ends = match c {
            '\n' => true,
            '.' | '!' | '?' => text[next..].starts_with(char::is_whitespace),
            '。' | '！' | '？' | '；' => true,
            ',' | ';' | ':' => parts.is_empty() && i - start >= OPENING && text[next..].starts_with(' '),
            _ => false,
        };
        if ends || next == text.len() {
            let part = text[start..next].trim().trim_start_matches(['-', '*', '•', ' ']); // list marks are not said
            if part.contains(char::is_alphanumeric) {
                parts.push(part);
            }
            start = next;
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_starts_with_a_short_part() {
        assert_eq!(parts("Good evening, sir. It is 18.4 degrees."), ["Good evening, sir.", "It is 18.4 degrees."]);
        assert_eq!(
            parts("The processor is barely awake, sir, and all is well. One, two, and three things are left, sir."),
            ["The processor is barely awake,", "sir, and all is well.", "One, two, and three things are left, sir."]
        );
        assert_eq!(parts("Tombolnya:\n- Simpan\n- Batal"), ["Tombolnya:", "Simpan", "Batal"]);
        assert!(parts(" ... ").is_empty());
        assert_eq!(parts("好的。已经打开了！"), ["好的。", "已经打开了！"]);
    }

    #[test]
    fn silence_around_speech_is_cut() {
        let mut sound = vec![0.0; 44_100];
        sound.extend([0.5; 100]);
        sound.extend([0.0; 44_100]);
        assert_eq!(trim(&sound).len(), 1323 + 99 + 11_025);
        assert!(trim(&[]).is_empty());
    }
}
