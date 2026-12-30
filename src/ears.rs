//! Microphone to utterances, and from there to text.

mod key;
mod phrases;
mod score;
mod segmenter;
mod speaker;
mod turn;
mod wav;
mod whisper;

use crate::{log, phone};
use std::{
    collections::VecDeque,
    path::Path,
    sync::mpsc::{channel, Receiver, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, Sample, SampleFormat, SizedSample,
};

use self::segmenter::{resample, Segmenter};
pub use self::{
    key::watch as watch_key,
    phrases::{
        after_wake, cut_in, is_farewell, is_noise, is_only_stop, is_stop_order, is_unfinished, strip_echo, strip_wake, tidy, untagged, Cut,
    },
    score::score,
    speaker::{forget, learn, Speaker},
    turn::{Turn, MODEL as TURN_MODEL},
    whisper::{files as whisper_files, Whisper},
};
use crate::widget;

pub const RATE: u32 = 16_000;
const HELD_MOST: usize = RATE as usize * 30; // as long as a sentence without the key can be
const TAIL: usize = RATE as usize * 5 / 2; // what is checked for "stop" while Power speaks

struct Mic {
    /// None for the phone's microphone.
    _stream: Option<cpal::Stream>,
    audio: Receiver<Vec<f32>>,
    rate: u32,
}

fn stream<T>(device: &cpal::Device, config: cpal::StreamConfig) -> Result<(cpal::Stream, Receiver<Vec<f32>>), String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let (send, receive) = channel();
    let channels = config.channels as usize;
    let stream = device
        .build_input_stream(
            config,
            move |data: &[T], _: &_| {
                let mono = data.chunks(channels).map(|c| c.iter().map(|&s| f32::from_sample(s)).sum::<f32>() / c.len() as f32).collect();
                let _ = send.send(mono);
            },
            |e| {
                // Overruns happen under load and cost a few milliseconds of audio.
                let e = e.to_string();
                if !e.contains("underrun") {
                    eprintln!("microphone: {e}");
                }
            },
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, receive))
}

/// The microphone `POWER_MIC` names (part of its name is enough), else Windows' default.
fn microphone() -> Option<cpal::Device> {
    let host = cpal::default_host();
    let wanted = std::env::var("POWER_MIC").unwrap_or_default().trim().to_lowercase();
    if !wanted.is_empty() {
        let named = |d: &cpal::Device| d.description().is_ok_and(|about| format!("{about:?}").to_lowercase().contains(&wanted));
        match host.input_devices().ok().and_then(|mut all| all.find(named)) {
            Some(device) => return Some(device),
            None => log!("error: no microphone called {wanted}, using the default one"),
        }
    }
    host.default_input_device()
}

fn open_mic() -> Result<Mic, String> {
    let device = microphone().ok_or("no microphone found")?;
    log!("listening on {}", device.description().map(|d| d.name().to_string()).unwrap_or_default());
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    let rate = config.sample_rate();
    let (_stream, audio) = match config.sample_format() {
        SampleFormat::F32 => stream::<f32>(&device, config.into())?,
        SampleFormat::I16 => stream::<i16>(&device, config.into())?,
        SampleFormat::I32 => stream::<i32>(&device, config.into())?,
        other => return Err(format!("unsupported microphone format {other}")),
    };
    Ok(Mic { _stream: Some(_stream), audio, rate })
}

pub struct Ears {
    mic: Option<Mic>,
    live: bool,
    segmenter: Segmenter,
    ready: VecDeque<Vec<f32>>,
    tail: VecDeque<f32>,
    /// What was said since the talk key went down.
    held: Option<Vec<f32>>,
    /// The next utterance, and the one handed out last, were said with the key held.
    keyed: bool,
    pub by_key: bool,
}

impl Ears {
    pub fn microphone() -> Self {
        Self {
            mic: None,
            live: true,
            segmenter: Segmenter::new(),
            ready: VecDeque::new(),
            tail: VecDeque::new(),
            held: None,
            keyed: false,
            by_key: false,
        }
    }

    /// Recorded audio in place of the microphone.
    pub fn file(path: &Path) -> Result<Self, String> {
        let (samples, rate) = wav::read(path)?;
        let mut ears = Self { live: false, ..Self::microphone() };
        let mut audio = resample(&samples, rate);
        audio.extend(vec![0.0; RATE as usize * 2]); // the pause that ends the last sentence
        ears.segmenter.push(&audio, &mut ears.ready);
        Ok(ears)
    }

    /// False for a recording, which ends.
    pub fn is_live(&self) -> bool {
        self.live
    }

    /// The next utterance. None when nothing started before `deadline`, or the file ended.
    /// A lost microphone is reported and reopened; it never ends the program.
    pub fn next(&mut self, deadline: Option<Instant>) -> Option<Vec<f32>> {
        self.by_key = false;
        loop {
            if let Some(utterance) = self.ready.pop_front() {
                self.by_key = std::mem::take(&mut self.keyed);
                return Some(utterance);
            }
            if !self.live || (!self.segmenter.speaking() && self.held.is_none() && deadline.is_some_and(|d| Instant::now() > d)) {
                return None;
            }
            self.switch_to_phone();
            let Some(mic) = &self.mic else {
                match open_mic() {
                    Ok(mic) => {
                        println!("listening (say \"hey Power\" or \"hello there\")");
                        self.mic = Some(mic);
                    }
                    Err(e) => {
                        eprintln!("microphone: {e}; trying again in 3 s");
                        thread::sleep(Duration::from_secs(3));
                    }
                }
                continue;
            };
            match mic.audio.recv_timeout(Duration::from_secs(3)) {
                Ok(chunk) => {
                    let audio = resample(&chunk, mic.rate);
                    self.take(&audio);
                }
                // A phone on a slow network is waited for; one that left closes its channel.
                Err(RecvTimeoutError::Timeout) if mic._stream.is_none() => {}
                Err(_) => {
                    eprintln!("microphone went quiet; reopening it");
                    self.mic = None;
                }
            }
        }
    }

    /// A phone that switched its microphone on is heard instead of the PC's.
    fn switch_to_phone(&mut self) {
        if let Some(audio) = phone::new_mic().filter(|_| self.live) {
            log!("listening on the phone");
            self.mic = Some(Mic { _stream: None, audio, rate: RATE });
        }
    }

    fn take(&mut self, audio: &[f32]) {
        widget::sound(audio);
        if !self.hold(key::held(), audio) {
            self.segmenter.push(audio, &mut self.ready);
        }
        self.tail.extend(audio);
        let extra = self.tail.len().saturating_sub(TAIL);
        self.tail.drain(..extra);
    }

    /// With the talk key down, everything up to its release is one utterance, whatever else is heard in the room.
    /// False when the key has nothing to do with this sound.
    fn hold(&mut self, down: bool, audio: &[f32]) -> bool {
        if !down && self.held.is_none() {
            return false;
        }
        let held = self.held.get_or_insert_with(|| {
            // What came before was not for Power, or is being replaced.
            self.segmenter = Segmenter::new();
            self.ready.clear();
            self.keyed = false;
            widget::set(widget::State::Listening);
            Vec::new()
        });
        let room = HELD_MOST - held.len();
        held.extend(&audio[..audio.len().min(room)]);
        if !down {
            let mut said = self.held.take().unwrap_or_default();
            widget::set(widget::State::Idle);
            // Whisper makes words of silence: a key that was only tapped says nothing.
            said.extend(vec![0.0; RATE as usize]);
            let mut speech = VecDeque::new();
            Segmenter::new().push(&said, &mut speech);
            if !speech.is_empty() {
                self.ready.push_back(said);
                self.keyed = true;
            }
        }
        true
    }

    /// The talk key is down, or was let go and what was said waits.
    pub fn has_key(&self) -> bool {
        self.held.is_some() || self.keyed
    }

    /// Take in what has arrived, without waiting.
    pub fn poll(&mut self) {
        self.switch_to_phone();
        while let Some((chunk, rate)) = self.mic.as_ref().and_then(|m| Some((m.audio.try_recv().ok()?, m.rate))) {
            self.take(&resample(&chunk, rate));
        }
    }

    /// Has the owner started talking again? Never for a recording: all of it is already there.
    pub fn resumed(&mut self) -> bool {
        self.poll();
        // A finished utterance this short (with its lead-in and closing pause) is a blip, not more words.
        self.live && (self.has_key() || self.ready.iter().any(|u| u.len() > RATE as usize * 14 / 10) || self.segmenter.surely_speaking())
    }

    /// The utterances finished since the last look, left in place for whoever asks next.
    pub fn since(&mut self, seen: &mut usize) -> Vec<Vec<f32>> {
        self.poll();
        if *seen > self.ready.len() {
            *seen = 0;
        }
        let new = self.ready.iter().skip(*seen).cloned().collect();
        *seen = self.ready.len();
        new
    }

    /// The last moments of audio, if anything in them is loud enough to be speech.
    pub fn tail(&self) -> Option<Vec<f32>> {
        let audio: Vec<f32> = self.tail.iter().copied().collect();
        let level = (audio.iter().map(|s| s * s).sum::<f32>() / audio.len().max(1) as f32).sqrt();
        (level > 0.008).then_some(audio)
    }

    /// After an interruption: keep the words that did the interrupting.
    pub fn restart_from_tail(&mut self) {
        let audio: Vec<f32> = self.tail.drain(..).collect();
        self.segmenter = Segmenter::new();
        self.ready.clear();
        self.take(&audio);
    }

    /// Throw away what the microphone picked up meanwhile, such as Power's own voice. Not what the key was held for.
    pub fn flush(&mut self) {
        if !self.live || self.has_key() {
            return;
        }
        if let Some(mic) = &self.mic {
            while mic.audio.try_recv().is_ok() {}
        }
        self.segmenter = Segmenter::new();
        self.ready.clear();
        self.tail.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_with_the_key_held_is_one_request() {
        let mut ears = Ears::microphone();
        let (voice, quiet) = (vec![0.1; 16_000], vec![0.0; 16_000]);
        assert!(!ears.hold(false, &voice) && !ears.has_key());
        ears.ready.push_back(voice.clone()); // someone else, before
                                             // A pause that would end a sentence does not, as long as the key is down.
        for part in [&voice, &quiet, &voice] {
            assert!(ears.hold(true, part));
        }
        ears.flush();
        assert!(ears.hold(false, &quiet[..100]) && ears.has_key());
        ears.flush();
        ears.ready.push_back(voice.clone()); // someone else, after
        assert!(ears.next(None).is_some_and(|said| said.len() > 48_000) && ears.by_key);
        assert!(ears.next(None).is_some() && !ears.by_key);
        // Only tapped, and held too long.
        ears.hold(true, &quiet);
        ears.hold(false, &quiet);
        assert!(!ears.has_key() && ears.ready.is_empty());
        for _ in 0..40 {
            ears.hold(true, &voice);
        }
        ears.hold(false, &voice);
        assert_eq!(ears.ready[0].len(), HELD_MOST + 16_000);
    }
}
