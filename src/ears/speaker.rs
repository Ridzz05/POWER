//! How much a voice sounds like the owner's. It only tells: nothing is refused by it, and it is no lock, because a
//! recording or a clone of the owner sounds like the owner too.

use std::{fs, path::PathBuf};

use sherpa_onnx::{SpeakerEmbeddingExtractor, SpeakerEmbeddingExtractorConfig};

use super::{Ears, RATE};
use crate::{config, log, setup};

/// What is learned from, not counting anything shorter than `SHORTEST`.
const SENTENCES: usize = 5;
/// With the 0.6 s of silence that ends an utterance, about two seconds of talk. Less says little about a voice.
const SHORTEST: usize = RATE as usize * 26 / 10;

/// NVIDIA's TitaNet small, of five compared on the owner and 21 recordings of others: over two seconds the owner scored
/// 0.38 or more, even in another language than was learned from, and the others 0.25 or less.
pub struct Speaker {
    model: SpeakerEmbeddingExtractor,
    owner: Vec<f32>,
}

/// Numbers that describe the owner's voice, not a recording of it. Outside the repository.
fn owner_file() -> Result<PathBuf, String> {
    Ok(config::local()?.join("power-voice/owner.json"))
}

fn open(model: PathBuf) -> Result<SpeakerEmbeddingExtractor, String> {
    let path = model.to_string_lossy().into_owned();
    let config = SpeakerEmbeddingExtractorConfig { model: Some(path), ..Default::default() };
    SpeakerEmbeddingExtractor::create(&config).ok_or_else(|| format!("{} was not loaded", model.display()))
}

/// The voice in `audio` as a direction: two of the same person point nearly the same way.
fn print_of(model: &SpeakerEmbeddingExtractor, audio: &[f32]) -> Option<Vec<f32>> {
    let stream = model.create_stream()?;
    stream.accept_waveform(RATE as i32, audio);
    stream.input_finished();
    model.is_ready(&stream).then(|| model.compute(&stream))?.map(unit)
}

fn unit(mut v: Vec<f32>) -> Vec<f32> {
    let length = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
    v.iter_mut().for_each(|x| *x /= length);
    v
}

fn mean(prints: &[Vec<f32>]) -> Vec<f32> {
    unit((0..prints[0].len()).map(|i| prints.iter().map(|p| p[i]).sum()).collect())
}

/// 1 is the same voice; strangers are near 0.
fn alike(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

impl Speaker {
    /// None until `power learn` was run.
    pub fn load() -> Option<Self> {
        let text = fs::read_to_string(owner_file().ok()?).ok()?;
        let load = || -> Result<Self, String> {
            let owner: Vec<f32> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            let model = open(setup::speaker_model()?)?;
            if owner.len() != model.dim() as usize {
                return Err("it was learned with another model; run `power learn` again".into());
            }
            Ok(Self { model, owner })
        };
        load().map_err(|e| log!("error: the owner's voice is not known: {e}")).ok()
    }

    pub fn likeness(&self, audio: &[f32]) -> Option<f32> {
        print_of(&self.model, audio).map(|voice| alike(&voice, &self.owner))
    }
}

/// `power learn`: a few sentences from the owner, of which only the numbers are kept.
pub fn learn(mut ears: Ears) -> Result<(), String> {
    let model = open(setup::speaker_model()?)?;
    println!("Say {SENTENCES} sentences of about five seconds each, with a pause after each one, as you would to Power, in the languages you use with it.");
    let mut prints = Vec::new();
    while prints.len() < SENTENCES {
        let audio = ears.next(None).ok_or("the sound ended before there was enough of it")?;
        match print_of(&model, &audio).filter(|_| audio.len() >= SHORTEST) {
            Some(voice) => {
                prints.push(voice);
                println!("  {} of {SENTENCES}", prints.len());
            }
            None => println!("  too short, say a longer one"),
        }
    }
    let owner = mean(&prints);
    let least = prints.iter().map(|p| alike(p, &owner)).fold(1.0, f32::min);
    let path = owner_file()?;
    fs::write(&path, serde_json::json!(owner).to_string()).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("Learned; the sentence least like the others scored {least:.2}. Restart Power to use it.");
    Ok(())
}

pub fn forget() -> Result<(), String> {
    match fs::remove_file(owner_file()?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_is_compared_by_direction() {
        let owner = mean(&[unit(vec![3.0, 4.0]), unit(vec![6.0, 8.0])]);
        assert!((alike(&owner, &unit(vec![0.3, 0.4])) - 1.0).abs() < 1e-5, "loudness does not matter");
        assert!(alike(&owner, &unit(vec![-4.0, 3.0])).abs() < 1e-5);
        assert!(unit(vec![0.0, 0.0]).iter().all(|x| x.is_finite()));
    }

    /// With `LOCALAPPDATA` at an empty folder, as it replaces what was learned: `SPEECH=<wav of five sentences>`.
    #[test]
    #[ignore = "downloads the model and replaces the owner"]
    fn the_owner_is_learned_and_known_again() {
        let path = PathBuf::from(std::env::var("SPEECH").unwrap());
        learn(Ears::file(&path).unwrap()).unwrap();
        let speaker = Speaker::load().unwrap();
        let said = Ears::file(&path).unwrap().next(None).unwrap();
        assert!(speaker.likeness(&said).unwrap() > 0.6);
        forget().unwrap();
        assert!(Speaker::load().is_none() && forget().is_ok());
    }

    /// `SPEAKER=<folder> SPEAKER_MODEL=<onnx> cargo test --release voices_are_told_apart -- --ignored --nocapture`:
    /// learns from `learn_*.wav`, then scores pieces of `owner_*.wav` and `other_*.wav`.
    #[test]
    #[ignore = "needs a model and recordings"]
    fn voices_are_told_apart() {
        let model = open(std::env::var("SPEAKER_MODEL").unwrap().into()).unwrap();
        let mut files: Vec<_> = fs::read_dir(std::env::var("SPEAKER").unwrap()).unwrap().flatten().map(|f| f.path()).collect();
        files.sort();
        let read = |start: &str| -> Vec<(String, Vec<f32>)> {
            let name = |p: &PathBuf| p.file_stem().unwrap().to_string_lossy().into_owned();
            let mine = files.iter().filter(|p| name(p).starts_with(start));
            mine.map(|p| {
                let (samples, rate) = crate::ears::wav::read(p).unwrap();
                (name(p), crate::ears::segmenter::resample(&samples, rate))
            })
            .collect()
        };
        let learned: Vec<_> =
            read("learn_").iter().flat_map(|(_, a)| a.chunks(RATE as usize * 4)).filter_map(|a| print_of(&model, a)).collect();
        let owner = mean(&learned);
        for seconds in [1, 2, 4] {
            let mut worst = [1.0f32, -1.0];
            for (group, start) in ["owner_", "other_"].iter().enumerate() {
                for (name, audio) in read(start) {
                    let begun = std::time::Instant::now();
                    let scores: Vec<f32> = audio
                        .chunks_exact(RATE as usize * seconds)
                        .filter_map(|a| print_of(&model, a))
                        .map(|v| alike(&v, &owner))
                        .collect();
                    let (low, high) = scores.iter().fold((1.0f32, -1.0f32), |(l, h), s| (l.min(*s), h.max(*s)));
                    worst = if group == 0 { [worst[0].min(low), worst[1]] } else { [worst[0], worst[1].max(high)] };
                    println!(
                        "{seconds} s {name:<28} {low:.2}..{high:.2}  {} ms",
                        begun.elapsed().as_millis() / scores.len().max(1) as u128
                    );
                }
            }
            println!("{seconds} s: owner at least {:.2}, others at most {:.2}", worst[0], worst[1]);
        }
    }
}
