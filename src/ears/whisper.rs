//! Speech to text with whisper.cpp, which runs as a server on this PC.

use std::{
    path::{Path, PathBuf},
    process::{Child, Command},
    time::Duration,
};

use super::wav;
use crate::{lang, system};

const PORT: u16 = 8178;
/// How many times likelier than English Mandarin must be.
const STAY: f64 = 3.0;
/// Names it would otherwise mishear. No whole command: noise can come out as the prompt, and must not switch anything.
const WORDS: &str = "Peter, Power, bypass, GIMP, TERN.";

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

    /// What was said, and whether it was in the second language. `detect`: it may be in either language.
    pub fn transcribe(&mut self, samples: &[f32], detect: bool) -> Result<(String, bool), String> {
        let extra = if lang::chinese_enabled() { "zh" } else { "id" };
        let language = if detect && lang::both() {
            "auto"
        } else if lang::other() {
            extra
        } else {
            "en"
        };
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
             --{B}\r\nContent-Disposition: form-data; name=\"prompt\"\r\n\r\n{WORDS}\r\n\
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
        let mut other = language != "en" && language != "auto";
        if language == "auto" {
            // Only two languages are spoken here; a neighbour of the second is that one misheard.
            let chance = |l: &str| reply["language_probabilities"][l].as_f64().unwrap_or(0.0);
            let chinese = lang::chinese_enabled();
            let neighbours: &[&str] = if chinese { &["zh", "yue"] } else { &["id", "ms", "jw", "su"] };
            let (second, en) = (neighbours.iter().map(|l| chance(l)).sum::<f64>(), chance("en"));
            // Indonesian and English are told apart sentence by sentence, as the owner changes between them;
            // Mandarin is a fallback that has to be clear every time.
            other = if chinese { second > en * STAY } else { second > en };
            let (name, code) = match (other, chinese) {
                (true, true) => ("chinese", "zh"),
                (true, false) => ("indonesian", "id"),
                (false, _) => ("english", "en"),
            };
            if reply["language"] != name {
                return self.request(samples, code);
            }
        }
        let text = reply["text"].as_str().ok_or("no text in the answer")?;
        Ok((text.split_whitespace().collect::<Vec<_>>().join(" "), other))
    }
}

impl Drop for Whisper {
    fn drop(&mut self) {
        self.stop();
    }
}
