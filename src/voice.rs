//! Power's voice, made on this machine and streamed: Supertonic, else Pocket TTS ("alba"), else Windows' own.

use std::{
    collections::VecDeque,
    io::Read,
    net::TcpStream,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SampleFormat, SizedSample,
};

use sherpa_onnx::OfflineTts;

use crate::{
    log, supertonic,
    widget::{self, State},
};

const PORT: u16 = 8188;
const VOICE: &str = "alba";
const RATE: f64 = 24_000.0; // what pocket-tts sends: mono 16-bit
const HEADER: usize = 44; // of the WAV it streams

pub struct Voice {
    supertonic: Option<Arc<OfflineTts>>,
    /// Supertonic was unloaded, and what is loading it again.
    rested: bool,
    loading: Option<thread::JoinHandle<Result<OfflineTts, String>>>,
    pocket: Option<Pocket>,
    windows: Option<tts::Tts>,
}

impl Voice {
    pub fn new() -> Self {
        let supertonic = supertonic::load().map_err(|e| log!("no Supertonic voice, trying Pocket TTS: {e}")).ok().map(Arc::new);
        let pocket = match supertonic {
            Some(_) => None,
            None => Pocket::start().map_err(|e| log!("no local voice, using Windows': {e}")).ok(),
        };
        let windows = tts::Tts::default().map(|mut tts| {
            if let Ok(voices) = tts.voices() {
                if let Some(english) = voices.iter().find(|v| v.language().to_string().starts_with("en")) {
                    let _ = tts.set_voice(english);
                }
            }
            tts
        });
        Self { supertonic, rested: false, loading: None, pocket, windows: windows.map_err(|e| eprintln!("no Windows voice: {e}")).ok() }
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
        let before = widget::set(State::Speaking);
        let spoken = match (&self.supertonic, &self.pocket) {
            (Some(tts), _) => {
                let (tts, text) = (tts.clone(), text.to_string());
                Some(play(&mut stop, supertonic::RATE, move |clip| {
                    let weak = Arc::downgrade(&clip);
                    drop(clip); // so that being cut off ends the work
                    supertonic::fill(&tts, &text, &weak);
                }))
            }
            (None, Some(p)) => Some(p.play(text, &mut stop)),
            (None, None) => None,
        };
        let spoken = spoken.and_then(|s| s.map_err(|e| log!("local voice failed: {e}")).ok());
        let cut = spoken.unwrap_or_else(|| self.say_windows(text, stop));
        widget::set(before);
        cut
    }

    fn say_windows(&mut self, text: &str, mut stop: impl FnMut() -> bool) -> bool {
        let Some(tts) = &mut self.windows else { return false };
        if let Err(e) = tts.speak(text, true) {
            eprintln!("voice: {e}");
            return false;
        }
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

pub type SharedClip = Mutex<Clip>;

/// Audio on its way to the speaker, played while it is still being made.
#[derive(Default)]
pub struct Clip {
    bytes: Vec<u8>, // half a sample left over
    pub samples: VecDeque<f32>,
    pub failed: Option<String>,
    pub started: bool,
    pub done: bool,
}

impl Clip {
    fn feed(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
        let whole = self.bytes.len() & !1;
        for pair in self.bytes.drain(..whole).collect::<Vec<_>>().chunks(2) {
            self.samples.push_back(i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0);
            self.started = true;
        }
    }
}

// shortcut: a server that dies is not restarted, the Windows voice takes over; restart it if that happens.
struct Pocket {
    server: Child,
    agent: ureq::Agent,
}

impl Pocket {
    fn start() -> Result<Self, String> {
        let local = std::env::var("LOCALAPPDATA").map_err(|_| "LOCALAPPDATA is not set")?;
        let folder = Path::new(&local).join(r"power-voice\pocket");
        let exe = std::fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .filter_map(|e| Some(e.ok()?.path().join("pocket-tts.exe")))
            .find(|p| p.is_file())
            .ok_or_else(|| format!("no pocket-tts.exe under {}", folder.display()))?;
        let server = Command::new(&exe)
            .args(["serve", "--host", "127.0.0.1", "--port", &PORT.to_string(), "--default-voice", VOICE])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot start {}: {e}", exe.display()))?;
        crate::system::tie(&server);
        let agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(60))).build().into();
        let mut pocket = Self { server, agent };
        for _ in 0..120 {
            thread::sleep(Duration::from_millis(500));
            if !matches!(pocket.server.try_wait(), Ok(None)) {
                return Err(format!("pocket-tts stopped at once; is port {PORT} taken?"));
            }
            if TcpStream::connect(("127.0.0.1", PORT)).is_ok() {
                // Load the voice now, not during the first reply.
                let clip = Arc::default();
                fetch(&pocket.agent, "Ready.", &clip);
                let failed = clip.lock().unwrap().failed.take();
                return failed.map_or(Ok(pocket), Err);
            }
        }
        Err("pocket-tts did not come up within 60 s".into())
    }

    fn play(&self, text: &str, stop: &mut impl FnMut() -> bool) -> Result<bool, String> {
        let (agent, text) = (self.agent.clone(), text.to_string());
        play(stop, RATE, move |clip| fetch(&agent, &text, &clip))
    }
}

/// Plays what `fill` puts in the clip. True when cut off. An error means nothing was heard.
fn play(stop: &mut impl FnMut() -> bool, rate: f64, fill: impl FnOnce(Arc<SharedClip>) + Send + 'static) -> Result<bool, String> {
    let asked = Instant::now();
    let clip = Arc::new(Mutex::new(Clip::default()));
    let filled = clip.clone();
    thread::spawn(move || fill(filled));
    let _speaker = speaker(clip.clone(), rate)?; // opening it takes a moment, so the speech is begun first
    let mut waiting = true;
    loop {
        thread::sleep(Duration::from_millis(100));
        {
            let clip = clip.lock().unwrap();
            if waiting && clip.started {
                waiting = false;
                log!("voice: first sound within {:.1} s", asked.elapsed().as_secs_f32());
            }
            if clip.done && clip.samples.is_empty() {
                if let (false, Some(e)) = (clip.started, &clip.failed) {
                    return Err(e.clone());
                }
                break;
            }
        }
        // Not under the lock: `stop` transcribes, and the audio must keep playing.
        if stop() {
            return Ok(true);
        }
    }
    thread::sleep(Duration::from_millis(300)); // the sound card's buffer and the room's echo
    Ok(false)
}

impl Drop for Pocket {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

/// Reads the reply into the clip, and gives up once nobody else holds it.
fn fetch(agent: &ureq::Agent, text: &str, clip: &Arc<Mutex<Clip>>) {
    let result = (|| -> Result<(), String> {
        let response = agent
            .post(format!("http://127.0.0.1:{PORT}/tts"))
            .send_form([("text", text)])
            .map_err(|e| e.to_string())?;
        let mut body = response.into_body().into_reader();
        body.read_exact(&mut [0; HEADER]).map_err(|e| e.to_string())?;
        let mut buffer = [0; 4096];
        while Arc::strong_count(clip) > 1 || !clip.lock().unwrap().started {
            match body.read(&mut buffer).map_err(|e| e.to_string())? {
                0 => break,
                n => clip.lock().unwrap().feed(&buffer[..n]),
            }
        }
        Ok(())
    })();
    let mut clip = clip.lock().unwrap();
    clip.failed = result.err();
    clip.done = true;
}

/// Plays the clip on the default speaker until dropped.
fn speaker(clip: Arc<Mutex<Clip>>, rate: f64) -> Result<cpal::Stream, String> {
    let device = cpal::default_host().default_output_device().ok_or("no speaker found")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    match config.sample_format() {
        SampleFormat::F32 => output::<f32>(&device, config.into(), clip, rate),
        SampleFormat::I16 => output::<i16>(&device, config.into(), clip, rate),
        SampleFormat::I32 => output::<i32>(&device, config.into(), clip, rate),
        other => Err(format!("unsupported speaker format {other}")),
    }
}

fn output<T>(device: &cpal::Device, config: cpal::StreamConfig, clip: Arc<Mutex<Clip>>, rate: f64) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let step = rate / config.sample_rate as f64;
    let (mut from, mut to, mut at) = (0.0f32, 0.0f32, 1.0f64);
    let mut played = Vec::new();
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &_| {
                let mut clip = clip.lock().unwrap();
                for frame in data.chunks_mut(channels) {
                    while at >= 1.0 {
                        let Some(next) = clip.samples.pop_front() else { break };
                        (from, to, at) = (to, next, at - 1.0);
                    }
                    let mut sample = 0.0;
                    if at < 1.0 {
                        sample = from + (to - from) * at as f32;
                        at += step;
                    }
                    frame.fill(T::from_sample(sample));
                    played.push(sample);
                }
                widget::sound(&played);
                played.clear();
            },
            |e| {
                let e = e.to_string();
                if !e.contains("underrun") {
                    eprintln!("speaker: {e}");
                }
            },
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::Clip;

    #[test]
    fn samples_split_across_reads() {
        let mut clip = Clip::default();
        clip.feed(&[0x00]);
        assert!(!clip.started);
        clip.feed(&[0x40, 0x00]);
        clip.feed(&[0xc0]);
        assert_eq!(clip.samples, [0.5, -0.5]);
    }
}
