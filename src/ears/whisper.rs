//! Speech to text with whisper.cpp, which runs as a server on this PC.

use std::{
    path::{Path, PathBuf},
    process::{Child, Command},
    time::Duration,
};

use super::wav;
use crate::{lang, system};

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
        let server = system::start_server(Command::new(exe).arg("-m").arg(self.dir.join(r"models\ggml-large-v3-turbo-q5_0.bin")).args([
            "-l",
            "en",
            "--host",
            "127.0.0.1",
            "--port",
            &PORT.to_string(),
        ]))?;
        system::wait_for_port("whisper-server", self.server.insert(server), PORT)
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
        body.extend(wav::encode(samples));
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
