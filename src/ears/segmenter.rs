//! Cuts the sound of a room into utterances.

use std::collections::VecDeque;

use super::RATE;

const FRAME: usize = 480; // 30 ms
const PREROLL: usize = 13; // 0.4 s: the soft start of a word is under the threshold
const END_SILENCE: usize = 20; // 0.6 s: a longer pause is handled by joining, not by waiting
const MIN_VOICED: usize = 5;
/// To drop an answer already being made takes more than a cough or a click: 0.45 s of voice.
const TALKING_ON: usize = 15;
const MAX_FRAMES: usize = 1000; // 30 s
const NOISE_WINDOW: usize = 100; // 3 s: talking dips to the room's level more often than that

/// Splits a 16 kHz stream into utterances by loudness.
pub struct Segmenter {
    noise: f32,
    /// How loud the latest frames were.
    levels: VecDeque<f32>,
    pending: Vec<f32>,
    recent: VecDeque<Vec<f32>>,
    utterance: Vec<f32>,
    voiced: usize,
    silent: usize,
}

impl Segmenter {
    pub fn new() -> Self {
        Self {
            noise: 0.003,
            levels: VecDeque::new(),
            pending: Vec::new(),
            recent: VecDeque::new(),
            utterance: Vec::new(),
            voiced: 0,
            silent: 0,
        }
    }

    pub fn speaking(&self) -> bool {
        !self.utterance.is_empty()
    }

    /// Speaking for long enough to be sure that it is speech.
    pub fn surely_speaking(&self) -> bool {
        self.voiced >= TALKING_ON && self.speaking()
    }

    pub fn push(&mut self, samples: &[f32], out: &mut VecDeque<Vec<f32>>) {
        self.pending.extend_from_slice(samples);
        while self.pending.len() >= FRAME {
            let frame: Vec<f32> = self.pending.drain(..FRAME).collect();
            let level = (frame.iter().map(|s| s * s).sum::<f32>() / FRAME as f32).sqrt();
            // A sound that never dips, such as a fan or a hissing phone mic, is the room and not
            // speech: without this it counted as talking until the 30 s limit.
            self.levels.push_back(level);
            if self.levels.len() > NOISE_WINDOW {
                self.levels.pop_front();
                self.noise = self.noise.max(self.levels.iter().copied().fold(f32::MAX, f32::min));
            }
            let loud = level > (self.noise * 3.0).max(0.008);
            if !self.speaking() {
                if !loud {
                    self.noise = self.noise * 0.95 + level * 0.05;
                    self.recent.push_back(frame);
                    if self.recent.len() > PREROLL {
                        self.recent.pop_front();
                    }
                    continue;
                }
                self.utterance.extend(self.recent.drain(..).flatten());
                (self.voiced, self.silent) = (0, 0);
            }
            self.utterance.extend(frame);
            if loud {
                self.voiced += 1;
                self.silent = 0;
            } else {
                self.silent += 1;
            }
            if self.silent >= END_SILENCE || self.utterance.len() >= MAX_FRAMES * FRAME {
                let done = std::mem::take(&mut self.utterance);
                if self.voiced >= MIN_VOICED {
                    out.push_back(done);
                }
            }
        }
    }
}

/// Downsample by averaging each window, which also filters out most aliasing.
pub fn resample(input: &[f32], from: u32) -> Vec<f32> {
    let step = from as f64 / RATE as f64;
    let length = (input.len() as f64 / step) as usize;
    (0..length)
        .map(|i| {
            let start = (i as f64 * step) as usize;
            let end = (((i + 1) as f64 * step) as usize).clamp(start + 1, input.len());
            input[start..end].iter().sum::<f32>() / (end - start) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_followed_by_a_pause_is_one_utterance() {
        let mut segmenter = Segmenter::new();
        let mut out = VecDeque::new();
        segmenter.push(&vec![0.0; 16_000], &mut out);
        segmenter.push(&vec![0.1; 16_000], &mut out);
        assert!(out.is_empty());
        segmenter.push(&vec![0.0; 16_000], &mut out);
        assert_eq!(out.len(), 1);
        segmenter.push(&vec![0.1; FRAME], &mut out); // a click, not speech
        segmenter.push(&vec![0.0; 16_000], &mut out);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn resampling_keeps_the_duration() {
        assert_eq!(resample(&vec![0.5; 48_000], 48_000).len(), 16_000);
        assert_eq!(resample(&vec![0.5; 44_100], 44_100).len(), 16_000);
    }

    #[test]
    fn steady_noise_does_not_count_as_talking() {
        let (mut segmenter, mut out) = (Segmenter::new(), VecDeque::new());
        let tone = |level: f32, seconds: f32| vec![level; (16_000.0 * seconds) as usize];
        segmenter.push(&tone(0.001, 1.0), &mut out);
        // A hiss starts and stays.
        segmenter.push(&tone(0.02, 8.0), &mut out);
        assert!(!segmenter.speaking() && out.len() == 1, "the hiss was still being recorded");
        // A sentence over the hiss still comes through, and ends.
        for _ in 0..4 {
            segmenter.push(&tone(0.2, 0.3), &mut out);
            segmenter.push(&tone(0.02, 0.15), &mut out);
        }
        segmenter.push(&tone(0.02, 1.0), &mut out);
        assert_eq!(out.len(), 2);
        assert!(out[1].len() < 16_000 * 4);
    }
}
