//! Whether a sentence was finished, by how it sounded: the voice falls at the end and hangs at a pause for thought.
//! The model is Smart Turn (pipecat-ai, BSD 2-clause), which hears the last 8 seconds.

use std::f32::consts::TAU;

use ort::{session::Session, value::TensorRef};

use super::RATE;
use crate::{config, log};

const SAMPLES: usize = RATE as usize * 8;
const WINDOW: usize = 400;
const HOP: usize = 160;
const FRAMES: usize = SAMPLES / HOP;
const BINS: usize = WINDOW / 2 + 1;
const MELS: usize = 80;
/// Under this it was not finished. On 200 Indonesian and 100 English recordings that end in Power's 0.6 s of
/// silence, 4 of 150 finished sentences were held back and 126 of 150 unfinished ones were caught.
const FINISHED: f32 = 0.3;

pub const MODEL: &str = "smart-turn-v3.2-cpu.onnx";

const RUNTIME: &str = if cfg!(windows) {
    "onnxruntime.dll"
} else if cfg!(target_os = "macos") {
    "libonnxruntime.dylib"
} else {
    "libonnxruntime.so"
};

pub struct Turn {
    session: Session,
    /// One row of `WINDOW` for every bin, windowed already: cosines, then sines.
    waves: Vec<f32>,
    /// One row of `BINS` for every mel band.
    bands: Vec<f32>,
}

impl Turn {
    /// None without the model file: then only the words tell, as before.
    pub fn load() -> Option<Self> {
        let path = config::local().ok()?.join("power-whisper/models").join(MODEL);
        if !path.is_file() {
            return None;
        }
        let load = || -> Result<Session, Box<dyn std::error::Error>> {
            // The one that came with sherpa-onnx, beside the program (some folders up in a test): Windows' own is too old.
            let exe = std::env::current_exe()?;
            let runtime = exe.ancestors().skip(1).map(|dir| dir.join(RUNTIME)).find(|dll| dll.is_file());
            let runtime = ort::init_from(runtime.ok_or("the ONNX runtime library is missing")?)?.build()?;
            Ok(Session::builder(&runtime)?.with_intra_threads(2)?.with_intra_op_spinning(false)?.commit_from_file(&path)?)
        };
        let session = load().map_err(|e| log!("error: the end of a sentence is not listened for: {e}")).ok()?;
        Some(Self { session, waves: waves(), bands: bands() })
    }

    pub fn is_unfinished(&mut self, audio: &[f32]) -> bool {
        let sound = self.features(audio);
        let mut finished = || -> ort::Result<f32> {
            let input = TensorRef::from_array_view(([1, MELS, FRAMES], &sound[..]))?;
            let output = self.session.run(ort::inputs!["input_features" => input])?;
            Ok(output[0].try_extract_tensor::<f32>()?.1[0])
        };
        finished().map_err(|e| log!("error: {e}")).is_ok_and(|chance| chance < FINISHED)
    }

    /// The picture of the sound that Whisper's models take: loudness by pitch and time, in decibels of a kind.
    fn features(&self, audio: &[f32]) -> Vec<f32> {
        let audio = &audio[audio.len().saturating_sub(SAMPLES)..];
        let mean = audio.iter().sum::<f32>() / SAMPLES as f32;
        let spread = (audio.iter().map(|s| s * s).sum::<f32>() / SAMPLES as f32 - mean * mean + 1e-7).sqrt();
        // Shorter sounds stand at the end, after silence; both ends are mirrored by half a window.
        let lead = SAMPLES - audio.len();
        let at = |i: usize| {
            let i = i.abs_diff(WINDOW / 2);
            let i = if i < SAMPLES { i } else { 2 * (SAMPLES - 1) - i };
            (if i < lead { 0.0 } else { audio[i - lead] } - mean) / spread
        };
        let sound: Vec<f32> = (0..SAMPLES + WINDOW).map(at).collect();
        let mut picture = vec![0.0; MELS * FRAMES];
        let mut power = [0.0; BINS];
        for frame in 0..FRAMES {
            let piece = &sound[frame * HOP..][..WINDOW];
            let part = |wave: &[f32]| {
                // Eight sums side by side, which the compiler turns into one instruction.
                let mut sums = [0.0; 8];
                for (s, w) in piece.as_chunks::<8>().0.iter().zip(wave.as_chunks::<8>().0) {
                    (0..8).for_each(|i| sums[i] += s[i] * w[i]);
                }
                sums.iter().sum::<f32>()
            };
            for (bin, wave) in power.iter_mut().zip(self.waves.chunks(WINDOW * 2)) {
                *bin = part(&wave[..WINDOW]).powi(2) + part(&wave[WINDOW..]).powi(2);
            }
            for (mel, band) in self.bands.chunks(BINS).enumerate() {
                picture[mel * FRAMES + frame] = band.iter().zip(&power).map(|(b, p)| b * p).sum::<f32>().max(1e-10).log10();
            }
        }
        let loudest = picture.iter().copied().fold(f32::MIN, f32::max);
        picture.iter_mut().for_each(|p| *p = (p.max(loudest - 8.0) + 4.0) / 4.0);
        picture
    }
}

fn waves() -> Vec<f32> {
    let hann = |n: usize| 0.5 - 0.5 * (TAU * n as f32 / WINDOW as f32).cos();
    let wave = |bin: usize, turn: fn(f32) -> f32| (0..WINDOW).map(move |n| hann(n) * turn(TAU * (bin * n % WINDOW) as f32 / WINDOW as f32));
    (0..BINS).flat_map(|bin| wave(bin, f32::cos).chain(wave(bin, f32::sin))).collect()
}

/// Triangles that overlap by half, even in pitch up to 1 kHz and in ratio above it (Slaney's mel scale).
fn bands() -> Vec<f32> {
    let step = 6.4f32.ln() / 27.0;
    let top = 15.0 + (RATE as f32 / 2.0 / 1000.0).ln() / step;
    let hertz = |i: usize| {
        let mel = top * i as f32 / (MELS + 1) as f32;
        if mel < 15.0 {
            mel * 200.0 / 3.0
        } else {
            1000.0 * ((mel - 15.0) * step).exp()
        }
    };
    let band = |mel: usize| {
        let (low, middle, high) = (hertz(mel), hertz(mel + 1), hertz(mel + 2));
        (0..BINS).map(move |bin| {
            let f = bin as f32 * RATE as f32 / WINDOW as f32;
            ((f - low) / (middle - low)).min((high - f) / (high - middle)).max(0.0) * 2.0 / (high - low)
        })
    };
    (0..MELS).flat_map(band).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `TURN=<folder> cargo test --release sentences_end -- --ignored --nocapture`: WAV files with "_1_" in the name are
    /// finished, "_0_" are not. Prints each file's result for comparison.
    #[test]
    #[ignore = "needs the model and recordings"]
    fn sentences_end_by_their_sound() {
        let mut turn = Turn::load().expect("the model file");
        let mut count = std::collections::BTreeMap::<String, (usize, usize)>::new();
        let begun = std::time::Instant::now();
        let mut files = 0;
        for file in std::fs::read_dir(std::env::var("TURN").expect("a folder")).unwrap().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let audio = crate::ears::wav::read(&file.path()).unwrap().0;
            let entry = count.entry(name.split('_').take(2).collect::<Vec<_>>().join("_")).or_default();
            entry.0 += turn.is_unfinished(&audio) as usize;
            entry.1 += 1;
            files += 1;
        }
        println!("held back, of all: {count:?}; {} ms each", begun.elapsed().as_millis() / files);
    }
}
