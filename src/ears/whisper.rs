//! Speech to text with whisper.cpp, which runs as a server on this PC. With `POWER_STT=groq` and a `GROQ_API_KEY`, Groq's
//! Whisper is asked first: faster, but what the microphone picks up then leaves this PC. The local one stays as the fallback.

use std::{
    path::{Path, PathBuf},
    process::{Child, Command},
    time::{Duration, Instant},
};

use super::wav;
use crate::{config, lang, log, system};

const PORT: u16 = 8178;
const GROQ: &str = "https://api.groq.com/openai/v1/audio/transcriptions";
/// Without a connection, Groq is not tried again for this long, so that not every sentence waits for it.
const PAUSE: Duration = Duration::from_secs(60);
/// The first one that is there. The larger hears short Indonesian commands much better, for 0.7 GB more on the GPU.
const MODELS: [&str; 2] = ["ggml-large-v3-q5_0.bin", "ggml-large-v3-turbo-q5_0.bin"];
/// How many times likelier than English Mandarin must be.
const STAY: f64 = 3.0;
/// How sure of English it must be while Indonesian is spoken. Of short commands across a room, English ones were at 0.92
/// and more; Indonesian ones it took for English ("Put our music", "The top step") were nearly all under 0.7.
const SURE: f64 = 0.7;
/// Names it would otherwise mishear. No whole command: noise can come out as the prompt, and must not switch anything.
const WORDS: &str = "Peter, Power, bypass, GIMP, TERN.";
/// The same, and the words of short Indonesian commands, which it otherwise takes for other languages.
const KATA: &str = "Peter, Power, bypass, GIMP, TERN. Kata yang sering dipakai: buka, tutup, putar, ganti, cari, scroll, atas, bawah, \
                    perkecil, perbesar, matikan, setting, tab, file, folder, musik, warna, browser.";

/// Names of the owner's own that it should know, from `POWER_NAMES`: "Tulus, Semarang".
fn own_names() -> String {
    let names = std::env::var("POWER_NAMES").unwrap_or_default();
    let names: String = names.trim().trim_end_matches([',', '.']).chars().take(200).collect();
    if names.is_empty() {
        names
    } else {
        format!("{names}, ")
    }
}

/// Only asked for, so that no one's voice leaves the PC just because a key is lying around.
fn groq_key() -> Option<String> {
    let chosen = std::env::var("POWER_STT").is_ok_and(|stt| stt.trim().eq_ignore_ascii_case("groq"));
    std::env::var("GROQ_API_KEY").ok().map(|key| key.trim().to_string()).filter(|key| chosen && !key.is_empty())
}

/// Whether the language Groq named is the second one, or a neighbour it is misheard as.
fn named_other(heard: &str, chinese: bool) -> bool {
    let those: &[&str] = if chinese { &["chinese", "cantonese"] } else { &["indonesian", "malay", "javanese", "sundanese"] };
    those.iter().any(|name| heard.eq_ignore_ascii_case(name))
}

/// Whether it was the second language, by how likely each is and whether that is the one being spoken `now`.
fn is_other(second: f64, english: f64, now: bool, chinese: bool) -> bool {
    if chinese {
        // Mandarin is a fallback that has to be clear every time.
        return second > english * STAY;
    }
    // Indonesian and English are told apart sentence by sentence, as the owner changes between them.
    second > english || now && english < SURE
}

/// The server, and the model it is to use.
pub fn files(dir: &Path) -> (PathBuf, PathBuf) {
    let models = MODELS.map(|name| dir.join("models").join(name));
    let model = models.iter().find(|path| path.is_file()).unwrap_or(&models[1]).clone();
    let own = dir.join(if cfg!(windows) { "bin/Release/whisper-server.exe" } else { "bin/whisper-server" });
    let server = if cfg!(windows) || own.is_file() {
        own
    } else {
        // Else one that was installed some other way.
        let path = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&path).map(|folder| folder.join("whisper-server")).find(|file| file.is_file()).unwrap_or(own)
    };
    (server, model)
}

pub struct Whisper {
    dir: PathBuf,
    server: Option<Child>,
    agent: ureq::Agent,
    groq_failed: Option<Instant>,
}

impl Whisper {
    pub fn start() -> Result<Self, String> {
        let agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(60))).build().into();
        let mut whisper = Self { dir: config::local()?.join("power-whisper"), server: None, agent, groq_failed: None };
        whisper.launch()?;
        Ok(whisper)
    }

    fn launch(&mut self) -> Result<(), String> {
        self.stop();
        let (exe, model) = files(&self.dir);
        let server = system::start_server(Command::new(exe).arg("-m").arg(model).args([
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
        if let Some(key) = groq_key().filter(|_| self.groq_failed.is_none_or(|at| at.elapsed() > PAUSE)) {
            match self.request(samples, language, Some(&key)) {
                Ok(heard) => return Ok(heard),
                Err(e) => {
                    log!("  (groq: {e}; using the local Whisper)");
                    self.groq_failed = Some(Instant::now());
                }
            }
        }
        self.request(samples, language, None).or_else(|e| {
            eprintln!("whisper: {e}; restarting it");
            self.launch()?;
            self.request(samples, language, None)
        })
    }

    fn request(&self, samples: &[f32], language: &str, groq: Option<&str>) -> Result<(String, bool), String> {
        const B: &str = "power-audio-boundary";
        // Told the language spoken last, the local one skips a pass over the audio; the odds still show when it was the other.
        let guess = if lang::other() {
            if lang::chinese_enabled() {
                "zh"
            } else {
                "id"
            }
        } else {
            "en"
        };
        // Groq writes an English sentence in Indonesian when given Indonesian words while it still has to tell which it is.
        let words = if language == "id" || language == "auto" && groq.is_none() && lang::indonesian() { KATA } else { WORDS };
        let mut body = String::new();
        let mut field = |name: &str, value: &str| {
            body += &format!("--{B}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n");
        };
        // The verbose answer costs the local server one more pass over the audio, for the odds of each language. Only
        // telling the language apart needs those.
        field("response_format", if language == "auto" || groq.is_some() { "verbose_json" } else { "json" });
        // Whisper works through 30 s however short the sentence is. 1024 covers 20 s and is half again as fast.
        if groq.is_none() && samples.len() < 16_000 * 18 {
            field("audio_ctx", "1024");
        }
        field("prompt", &format!("{}{words}", own_names()));
        if groq.is_some() {
            field("model", "whisper-large-v3-turbo");
        }
        // Groq finds the language by itself when none is named.
        if groq.is_none() || language != "auto" {
            field("language", if language == "auto" { guess } else { language });
        }
        body += &format!("--{B}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.wav\"\r\nContent-Type: audio/wav\r\n\r\n");
        let mut body = body.into_bytes();
        body.extend(wav::encode(samples));
        body.extend(format!("\r\n--{B}--\r\n").into_bytes());
        let mut post = match groq {
            Some(key) => self.agent.post(GROQ).header("Authorization", &format!("Bearer {key}")),
            None => self.agent.post(&format!("http://127.0.0.1:{PORT}/inference")),
        };
        if groq.is_some() {
            post = post.config().timeout_global(Some(Duration::from_secs(5))).build();
        }
        let reply: serde_json::Value = post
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
            // Groq names the language and gives no odds for the others.
            // shortcut: short English heard while Indonesian is spoken is taken as said; the local one asks for more.
            other = match groq {
                Some(_) => named_other(reply["language"].as_str().unwrap_or_default(), chinese),
                None => is_other(second, en, lang::other(), chinese),
            };
            let (name, code) = match (other, chinese) {
                (true, true) => ("chinese", "zh"),
                (true, false) => ("indonesian", "id"),
                (false, _) => ("english", "en"),
            };
            let right = match groq {
                Some(_) => reply["language"].as_str().is_some_and(|heard| heard.eq_ignore_ascii_case(name)),
                None => code == guess,
            };
            if !right {
                return self.request(samples, code, groq);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_groq_names_is_understood() {
        assert!(super::named_other("Indonesian", false) && super::named_other("malay", false) && super::named_other("Chinese", true));
        assert!(!super::named_other("English", false) && !super::named_other("Indonesian", true));
    }

    #[test]
    fn english_must_be_clear_while_indonesian_is_spoken() {
        assert!(is_other(0.01, 0.65, true, false) && !is_other(0.01, 0.92, true, false));
        assert!(is_other(0.4, 0.3, false, false) && !is_other(0.01, 0.65, false, false));
        assert!(!is_other(0.4, 0.3, true, true) && is_other(0.9, 0.05, false, true));
    }

    /// `HEAR=<folder> cargo test --release commands_are_heard -- --ignored --nocapture`: WAV files called
    /// "id_tutup tab_1.wav", after what is said in them. Power must not be running.
    #[test]
    #[ignore = "needs whisper.cpp and recordings"]
    fn commands_are_heard() {
        lang::speak_both();
        let mut whisper = Whisper::start().unwrap();
        let mut right = std::collections::BTreeMap::<String, (usize, usize)>::new();
        let plain = |text: &str| crate::text::words(&text.to_lowercase()).join(" ");
        let begun = std::time::Instant::now();
        for file in std::fs::read_dir(std::env::var("HEAR").expect("a folder")).unwrap().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let [language, said, voice] = name.trim_end_matches(".wav").split('_').collect::<Vec<_>>()[..] else { continue };
            lang::set(true);
            let heard = whisper.transcribe(&wav::read(&file.path()).unwrap().0, true).unwrap().0;
            let count = right.entry(format!("{language} {}", voice.split(' ').next().unwrap())).or_default();
            count.1 += 1;
            if plain(&heard) == said {
                count.0 += 1;
            } else {
                println!("{language} {voice}: {said} -> {heard}");
            }
        }
        println!("right, of all: {right:?} in {} s", begun.elapsed().as_secs());
    }
}
