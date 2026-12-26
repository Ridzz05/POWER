//! Microphone to text: cut speech at pauses, transcribe it with whisper.cpp.

use std::{
    collections::VecDeque,
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{channel, Receiver},
    thread,
    time::{Duration, Instant},
};

use crate::lang;
use cpal::{
    Sample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SampleFormat, SizedSample,
};

pub const RATE: u32 = 16_000;
const FRAME: usize = 480; // 30 ms
const PREROLL: usize = 13; // 0.4 s: the soft start of a word is under the threshold
const END_SILENCE: usize = 20; // 0.6 s: a longer pause is handled by joining, not by waiting
const MIN_VOICED: usize = 5;
const MAX_FRAMES: usize = 1000; // 30 s
const TAIL: usize = RATE as usize * 5 / 2; // what is checked for "stop" while Power speaks

/// Splits a 16 kHz stream into utterances by loudness.
pub struct Segmenter {
    noise: f32,
    pending: Vec<f32>,
    recent: VecDeque<Vec<f32>>,
    utterance: Vec<f32>,
    voiced: usize,
    silent: usize,
}

impl Segmenter {
    pub fn new() -> Self {
        Self { noise: 0.003, pending: Vec::new(), recent: VecDeque::new(), utterance: Vec::new(), voiced: 0, silent: 0 }
    }

    pub fn speaking(&self) -> bool {
        !self.utterance.is_empty()
    }

    pub fn push(&mut self, samples: &[f32], out: &mut VecDeque<Vec<f32>>) {
        self.pending.extend_from_slice(samples);
        while self.pending.len() >= FRAME {
            let frame: Vec<f32> = self.pending.drain(..FRAME).collect();
            let level = (frame.iter().map(|s| s * s).sum::<f32>() / FRAME as f32).sqrt();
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

fn is_greeting(word: &str) -> bool {
    // "High" is what whisper makes of "hai".
    matches!(word, "hey" | "hi" | "high" | "hay" | "okay" | "ok" | "hai" | "hei" | "halo" | "oke")
}

fn is_stop(word: &str) -> bool {
    matches!(word, "stop" | "berhenti" | "diam" | "setop")
}

/// The request after "hey Power" or "hello there", or None when the wake phrase is not there.
pub fn strip_wake(text: &str) -> Option<String> {
    let mut words = text.split_whitespace();
    let mut next = || {
        words
            .next()
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
    };
    let greeting = next()?;
    // Sometimes written as one word.
    if greeting.strip_suffix("power").is_some_and(is_greeting) {
        return Some(words.collect::<Vec<_>>().join(" "));
    }
    let name = next()?;
    let hello = matches!(greeting.as_str(), "hello" | "hallo") && name == "there";
    if !hello && !(is_greeting(&greeting) && name == "power") {
        return None;
    }
    Some(words.collect::<Vec<_>>().join(" "))
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

#[derive(Debug, PartialEq)]
pub enum Cut {
    Stop,
    Wake,
}

/// Said over Power. Only "stop" and "hey Power" count: without echo cancellation any other speech
/// may be Power's own voice, misheard, and it would cut itself off.
pub fn cut_in(heard: &str, saying: &str) -> Option<Cut> {
    let (heard, saying) = (words(heard), words(saying));
    let mine = |w: &str| saying.iter().any(|s| s == w);
    if !mine("power") && heard.windows(2).any(|p| matches!(p[0].as_str(), "hey" | "hai" | "hei" | "high") && p[1] == "power") {
        return Some(Cut::Wake);
    }
    heard.iter().any(|w| is_stop(w) && !mine(w)).then_some(Cut::Stop)
}

/// The recording of an interruption may begin with what Power was saying: the last few words of
/// it, or whole sentences heard back slightly wrong. Those are dropped.
pub fn strip_echo(text: &str, saying: &str) -> String {
    let saying = words(saying);
    let mut rest = text.trim();
    // Never the last sentence: that is the one the owner is most likely to have said.
    while let Some(end) = rest.find(['.', '!', '?']) {
        let (first, after) = rest.split_at(end + 1);
        let said = words(first);
        let echoed = said.iter().filter(|w| saying.contains(w)).count();
        if after.trim().is_empty() || said.len() < 3 || echoed * 10 < said.len() * 7 {
            break;
        }
        rest = after.trim_start();
    }
    rest.split_whitespace()
        .skip_while(|w| words(w).iter().all(|w| saying.contains(w)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Said to send Power to sleep until the wake phrase. Nothing said aloud ends the program: with
/// nobody listening there would be no way to call it back.
pub fn is_farewell(request: &str) -> bool {
    let mut all = words(request);
    all.pop_if(|w| w == "power");
    if all.first().is_some_and(|w| w == "power") {
        all.remove(0);
    }
    matches!(
        all.join(" ").as_str(),
        "goodbye" | "good bye" | "bye" | "bye bye" | "go to sleep" | "sleep" | "go away" | "turn off"
            | "shut down" | "shut yourself down" | "turn yourself off"
            | "selamat tinggal" | "sampai jumpa" | "sampai nanti" | "dadah" | "tidur" | "tidurlah" | "tidur dulu"
            | "istirahat" | "istirahatlah" | "istirahat dulu" | "matikan dirimu"
    )
}

pub fn is_only_stop(request: &str) -> bool {
    let all = words(request);
    !all.is_empty() && all.iter().all(|w| is_stop(w))
}

/// Like `strip_wake`, but the wake phrase may follow the tail end of Power's own sentence.
pub fn after_wake(text: &str) -> Option<String> {
    let all: Vec<&str> = text.split_whitespace().collect();
    (0..all.len()).rev().find_map(|i| strip_wake(&all[i..].join(" ")))
}

/// A pause after "and", "to" or a comma is not the end of the request.
pub fn is_unfinished(text: &str) -> bool {
    let t = text.trim();
    t.ends_with([',', '-'])
        || t.ends_with("...")
        || words(t).last().is_some_and(|w| {
            matches!(w.as_str(), "and" | "or" | "but" | "then" | "the" | "a" | "an" | "to" | "for" | "with" | "of" | "my"
                | "dan" | "atau" | "tapi" | "lalu" | "terus" | "yang" | "untuk" | "ke" | "di" | "dari" | "dengan")
        })
}

/// Whisper writes these for silence and background noise.
pub fn is_noise(text: &str) -> bool {
    let t = text.trim();
    if t.starts_with(['[', '(', '*']) && t.ends_with([']', ')', '*']) {
        return true;
    }
    // Noise is sometimes written as a stray character of another script.
    if !t.chars().any(|c| c.is_ascii_alphanumeric()) {
        return true;
    }
    let bare: String = t.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
    matches!(bare.trim(), "" | "you" | "bye" | "thank you" | "thanks for watching" | "thank you for watching" | "terima kasih" | "terima kasih telah menonton")
}

struct Mic {
    _stream: cpal::Stream,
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
                let mono = data
                    .chunks(channels)
                    .map(|c| c.iter().map(|&s| f32::from_sample(s)).sum::<f32>() / c.len() as f32)
                    .collect();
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

fn open_mic() -> Result<Mic, String> {
    let device = cpal::default_host().default_input_device().ok_or("no microphone found")?;
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    let rate = config.sample_rate();
    let (_stream, audio) = match config.sample_format() {
        SampleFormat::F32 => stream::<f32>(&device, config.into())?,
        SampleFormat::I16 => stream::<i16>(&device, config.into())?,
        SampleFormat::I32 => stream::<i32>(&device, config.into())?,
        other => return Err(format!("unsupported microphone format {other}")),
    };
    Ok(Mic { _stream, audio, rate })
}

pub struct Ears {
    mic: Option<Mic>,
    live: bool,
    segmenter: Segmenter,
    ready: VecDeque<Vec<f32>>,
    tail: VecDeque<f32>,
}

impl Ears {
    pub fn microphone() -> Self {
        Self { mic: None, live: true, segmenter: Segmenter::new(), ready: VecDeque::new(), tail: VecDeque::new() }
    }

    /// Recorded audio in place of the microphone.
    pub fn file(path: &Path) -> Result<Self, String> {
        let (samples, rate) = read_wav(path)?;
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
        loop {
            if let Some(utterance) = self.ready.pop_front() {
                return Some(utterance);
            }
            if !self.live || (!self.segmenter.speaking() && deadline.is_some_and(|d| Instant::now() > d)) {
                return None;
            }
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
                Err(_) => {
                    eprintln!("microphone went quiet; reopening it");
                    self.mic = None;
                }
            }
        }
    }

    fn take(&mut self, audio: &[f32]) {
        crate::widget::sound(audio);
        self.segmenter.push(audio, &mut self.ready);
        self.tail.extend(audio);
        let extra = self.tail.len().saturating_sub(TAIL);
        self.tail.drain(..extra);
    }

    /// Take in what has arrived, without waiting.
    pub fn poll(&mut self) {
        while let Some((chunk, rate)) = self.mic.as_ref().and_then(|m| Some((m.audio.try_recv().ok()?, m.rate))) {
            self.take(&resample(&chunk, rate));
        }
    }

    /// Has the owner started talking again? Never for a recording: all of it is already there.
    pub fn resumed(&mut self) -> bool {
        self.poll();
        self.live && (!self.ready.is_empty() || self.segmenter.voiced >= MIN_VOICED && self.segmenter.speaking())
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

    /// Throw away what the microphone picked up meanwhile, such as Power's own voice.
    pub fn flush(&mut self) {
        if !self.live {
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

fn read_wav(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let (mut at, mut rate, mut channels) = (12, 0, 0);
    while at + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        let body = &bytes[at + 8..(at + 8 + size).min(bytes.len())];
        match &bytes[at..at + 4] {
            b"fmt " if body.len() >= 16 => {
                if body[0] != 1 || body[14] != 16 {
                    return Err("only 16-bit PCM WAV is supported".into());
                }
                channels = body[2] as usize;
                rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
            }
            b"data" if channels > 0 => {
                let samples: Vec<f32> = body.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
                let mono = samples.chunks(channels).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
                return Ok((mono, rate));
            }
            _ => {}
        }
        at += 8 + size + size % 2;
    }
    Err("the WAV file has no audio".into())
}

fn wav(samples: &[f32]) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 1, 0]); // PCM, mono
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    for s in samples {
        out.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    out
}

const PORT: u16 = 8178;
/// How many times likelier the other language must be before the conversation changes to it.
const STAY: f64 = 3.0;

pub struct Whisper {
    dir: PathBuf,
    server: Option<Child>,
    agent: ureq::Agent,
}

impl Whisper {
    pub fn start() -> Result<Self, String> {
        let local = std::env::var("LOCALAPPDATA").map_err(|_| "LOCALAPPDATA is not set")?;
        let agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(60))).build().into();
        let mut whisper = Self { dir: Path::new(&local).join("power-whisper"), server: None, agent };
        whisper.launch()?;
        Ok(whisper)
    }

    fn launch(&mut self) -> Result<(), String> {
        self.stop();
        let exe = self.dir.join(r"bin\Release\whisper-server.exe");
        let child = Command::new(&exe)
            .arg("-m")
            .arg(self.dir.join(r"models\ggml-large-v3-turbo-q5_0.bin"))
            .args(["-l", "en", "--host", "127.0.0.1", "--port", &PORT.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot start {}: {e}", exe.display()))?;
        crate::system::tie(&child);
        self.server = Some(child);
        for _ in 0..120 {
            thread::sleep(Duration::from_millis(500));
            if self.server.as_mut().is_some_and(|c| !matches!(c.try_wait(), Ok(None))) {
                return Err(format!("whisper-server stopped at once; is port {PORT} taken?"));
            }
            if TcpStream::connect(("127.0.0.1", PORT)).is_ok() {
                return Ok(());
            }
        }
        Err("whisper-server did not come up within 60 s".into())
    }

    fn stop(&mut self) {
        if let Some(mut child) = self.server.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// What was said, and whether it was Indonesian. `detect`: it may be in either language.
    pub fn transcribe(&mut self, samples: &[f32], detect: bool) -> Result<(String, bool), String> {
        let language = if detect && lang::both() { "auto" } else { lang::pick("en", "id") };
        self.request(samples, language).or_else(|e| {
            eprintln!("whisper: {e}; restarting it");
            self.launch()?;
            self.request(samples, language)
        })
    }

    fn request(&self, samples: &[f32], language: &str) -> Result<(String, bool), String> {
        const B: &str = "power-audio-boundary";
        let mut body = format!(
            "--{B}\r\nContent-Disposition: form-data; name=\"response_format\"\r\n\r\nverbose_json\r\n\
             --{B}\r\nContent-Disposition: form-data; name=\"language\"\r\n\r\n{language}\r\n\
             --{B}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .into_bytes();
        body.extend(wav(samples));
        body.extend(format!("\r\n--{B}--\r\n").into_bytes());
        let reply: serde_json::Value = self
            .agent
            .post(&format!("http://127.0.0.1:{PORT}/inference"))
            .header("Content-Type", &format!("multipart/form-data; boundary={B}"))
            .send(&body[..])
            .and_then(|mut r| r.body_mut().read_json())
            .map_err(|e| e.to_string())?;
        let mut indonesian = language == "id";
        if language == "auto" {
            // Only two languages are spoken here; Malay and its neighbours are Indonesian misheard.
            let chance = |l: &str| reply["language_probabilities"][l].as_f64().unwrap_or(0.0);
            let (id, en) = (["id", "ms", "jw", "su"].map(chance).iter().sum::<f64>(), chance("en"));
            // A name or a short, unclear sound can be either: it stays in the language being spoken.
            indonesian = if lang::indonesian() { id * STAY > en } else { id > en * STAY };
            let (name, code) = if indonesian { ("indonesian", "id") } else { ("english", "en") };
            if reply["language"] != name {
                return self.request(samples, code);
            }
        }
        let text = reply["text"].as_str().ok_or("no text in the answer")?;
        Ok((text.split_whitespace().collect::<Vec<_>>().join(" "), indonesian))
    }
}

impl Drop for Whisper {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wake_phrase_is_required() {
        assert_eq!(strip_wake("Hey, Power. Open Notepad."), Some("Open Notepad.".into()));
        assert_eq!(strip_wake("Okay Power"), Some(String::new()));
        assert_eq!(strip_wake("Hai Power, buka YouTube."), Some("buka YouTube.".into()));
        assert_eq!(strip_wake("Hello there."), Some(String::new()));
        assert_eq!(strip_wake("High power, buka YouTube."), Some("buka YouTube.".into()));
        assert_eq!(strip_wake("HeyPower, open YouTube."), Some("open YouTube.".into()));
        for other in ["the power is out", "Power off the computer", "hey there", "hey powerful friend", ""] {
            assert_eq!(strip_wake(other), None, "{other}");
        }
    }

    #[test]
    fn silence_fillers_are_not_requests() {
        for noise in ["[BLANK_AUDIO]", "(upbeat music)", "Thank you.", "Bye.", " . "] {
            assert!(is_noise(noise), "{noise}");
        }
        assert!(!is_noise("yes"));
        assert!(!is_noise("open my files"));
    }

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
    fn stop_interrupts_but_powers_own_words_do_not() {
        assert_eq!(cut_in("Stop.", "Your computer is fine."), Some(Cut::Stop));
        assert_eq!(cut_in("is fine hey, Power", "Your computer is fine."), Some(Cut::Wake));
        assert_eq!(cut_in("the bus stop", "Turn left at the bus stop."), None);
        assert_eq!(cut_in("your computer is fine", "Your computer is fine."), None);
        assert_eq!(after_wake("is fine. Hey Power, open Chrome."), Some("open Chrome.".into()));
        assert!(is_only_stop("Stop. Stop."));
        assert_eq!(cut_in("Berhenti.", "Kondisi komputer Tuan baik."), Some(Cut::Stop));
        assert!(is_only_stop("Berhenti."));
        assert_eq!(cut_in("Microsoft's Windows Terminal app store", "It is the Windows Terminal app."), None);
        let said = "Happy to help with the Roblox Studio project, or the robot image.";
        assert_eq!(strip_echo("I'm happy to help with the Roblox Studio project. Show captions.", said), "Show captions.");
        assert_eq!(strip_echo("Open the Roblox Studio project.", said), "Open the Roblox Studio project.");
        assert_eq!(strip_echo("is fine. Open Chrome.", "Your computer is fine."), "Open Chrome.");
        assert!(!is_only_stop("stop the music"));
    }

    #[test]
    fn stray_characters_are_noise() {
        assert!(is_noise("\u{96f6}") && is_noise("...") && !is_noise("Stop."));
    }

    #[test]
    fn farewells_are_whole_sentences() {
        for text in ["Goodbye, Power.", "Bye, Power.", "Go to sleep", "Power, shut down.", "Sampai nanti, Power."] {
            assert!(is_farewell(text), "{text}");
        }
        for text in ["shut down the computer", "say goodbye to him", "matikan komputer"] {
            assert!(!is_farewell(text), "{text}");
        }
    }

    #[test]
    fn a_dangling_word_means_more_is_coming() {
        for more in ["open Chrome and", "search for,", "I want to"] {
            assert!(is_unfinished(more), "{more}");
        }
        for done in ["open Chrome.", "what time is it?", ""] {
            assert!(!is_unfinished(done), "{done}");
        }
    }

    #[test]
    fn resampling_keeps_the_duration() {
        assert_eq!(resample(&vec![0.5; 48_000], 48_000).len(), 16_000);
        assert_eq!(resample(&vec![0.5; 44_100], 44_100).len(), 16_000);
    }
}
