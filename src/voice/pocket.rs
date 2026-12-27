//! Pocket TTS ("alba"), an English voice that runs as a server on this PC.

use std::{
    io::Read,
    path::Path,
    process::{Child, Command},
    sync::{Arc, Mutex},
    time::Duration,
};

use super::playback::{play, Clip};
use crate::system;

const PORT: u16 = 8188;
/// Used unless `POWER_VOICE` names another of Pocket's voices, such as george, paul or charles.
const VOICE: &str = "alba";
const RATE: f64 = 24_000.0; // what pocket-tts sends: mono 16-bit
const HEADER: usize = 44; // of the WAV it streams

pub struct Pocket {
    server: Child,
    agent: ureq::Agent,
}

impl Pocket {
    pub fn start() -> Result<Self, String> {
        let local = std::env::var("LOCALAPPDATA").map_err(|_| "LOCALAPPDATA is not set")?;
        let folder = Path::new(&local).join(r"power-voice\pocket");
        let exe = std::fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .filter_map(|e| Some(e.ok()?.path().join("pocket-tts.exe")))
            .find(|p| p.is_file())
            .ok_or_else(|| format!("no pocket-tts.exe under {}", folder.display()))?;
        let voice = std::env::var("POWER_VOICE").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| VOICE.into());
        let mut server = system::start_server(Command::new(exe).args([
            "serve",
            "--host",
            "127.0.0.1",
            "--port",
            &PORT.to_string(),
            "--default-voice",
            voice.trim(),
        ]))?;
        let agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(60))).build().into();
        let up = system::wait_for_port("pocket-tts", &mut server, PORT);
        let pocket = Self { server, agent }; // from here on it is stopped when anything fails
        up?;
        // Load the voice now, not during the first reply.
        let clip = Arc::default();
        fetch(&pocket.agent, "Ready.", &clip);
        let failed = clip.lock().unwrap().failed.take();
        failed.map_or(Ok(pocket), Err)
    }

    /// Whether its server is still there.
    pub fn is_running(&mut self) -> bool {
        matches!(self.server.try_wait(), Ok(None))
    }

    pub fn play(&self, text: &str, stop: &mut impl FnMut() -> bool) -> Result<bool, String> {
        let (agent, text) = (self.agent.clone(), text.to_string());
        play(stop, RATE, move |clip| fetch(&agent, &text, &clip))
    }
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
        let response = agent.post(format!("http://127.0.0.1:{PORT}/tts")).send_form([("text", text)]).map_err(|e| e.to_string())?;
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
