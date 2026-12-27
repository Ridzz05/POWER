//! `power status`: what is installed and running, and what is missing, without starting anything.

use std::{
    net::TcpStream,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{config::Config, ears, phone, system};

struct Line {
    good: bool,
    what: &'static str,
    /// How it is, or what to do about it.
    how: String,
}

fn line(good: bool, what: &'static str, how: impl Into<String>) -> Line {
    Line { good, what, how: how.into() }
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// A file Power needs: its name when it is there, else where it belongs.
fn file(what: &'static str, path: &Path) -> Line {
    match path.is_file() {
        true => line(true, what, name(path)),
        false => line(false, what, format!("missing, `power setup` downloads it: {}", path.display())),
    }
}

fn voice(folder: &Path) -> Line {
    let supertonic = folder.join(r"sherpa-onnx-supertonic-3-tts-int8-2026-05-11\voice.bin").is_file();
    let pocket = folder.join("pocket").is_dir();
    match (supertonic, pocket) {
        (true, true) => line(true, "Voice", "Supertonic and Pocket TTS"),
        (true, false) => line(true, "Voice", "Supertonic"),
        (false, true) => line(true, "Voice", "Pocket TTS, English only"),
        (false, false) => line(true, "Voice", "Windows' own; Supertonic and Pocket TTS are not installed"),
    }
}

/// Used and all memory of the graphics card, where NVIDIA's tool can tell.
fn gpu() -> Line {
    let asked = Command::new("nvidia-smi").args(["--query-gpu=name,memory.used,memory.total", "--format=csv,noheader"]).output();
    let told = asked.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().replace('\n', "; "));
    match told {
        Some(told) => line(true, "Graphics card", told),
        None => line(false, "Graphics card", "no NVIDIA card found; the CUDA build of whisper.cpp needs one"),
    }
}

fn model() -> Vec<Line> {
    match Config::load() {
        Err(e) => vec![line(false, "Settings", e)],
        Ok(config) => {
            let place = if config.server.is_some() { "on this PC" } else { "at a provider" };
            vec![line(true, "Settings", ".env is complete"), line(true, "Language model", format!("{}, {place}", config.model))]
        }
    }
}

/// False when something Power cannot do without is missing.
pub fn show() -> Result<(), String> {
    let local = PathBuf::from(std::env::var("LOCALAPPDATA").map_err(|_| "LOCALAPPDATA is not set")?);
    let running = TcpStream::connect(("127.0.0.1", system::PORT)).is_ok();
    let mut lines = vec![
        line(true, "Power", if running { "running" } else { "not running" }),
        line(true, "Start at logon", if system::starts_at_logon() { "on" } else { "off" }),
    ];
    lines.extend(model());
    let (server, whisper) = ears::whisper_files(&local.join("power-whisper"));
    lines.push(file("Speech recognition", &server));
    lines.push(file("Speech model", &whisper));
    let turn = local.join("power-whisper").join("models").join(ears::TURN_MODEL);
    let turn = if turn.is_file() { ears::TURN_MODEL } else { "not installed (optional)" };
    lines.push(line(true, "End of a sentence", turn));
    lines.push(voice(&local.join("power-voice")));
    lines.push(line(true, "Phone", if phone::is_paired() { "paired" } else { "not paired" }));
    lines.push(gpu());
    for Line { good, what, how } in &lines {
        println!("{} {what:<19} {how}", if *good { "  " } else { "! " });
    }
    match lines.iter().filter(|l| !l.good).count() {
        0 => Ok(()),
        1 => Err("one thing needs attention, marked with !".into()),
        n => Err(format!("{n} things need attention, marked with !")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_told_with_its_place() {
        let missing = file("Speech model", Path::new(r"C:\nowhere\model.bin"));
        assert!(!missing.good && missing.how.ends_with(r"power setup` downloads it: C:\nowhere\model.bin"));
        let there = std::env::current_exe().unwrap();
        assert!(file("Program", &there).good);
        assert!(voice(Path::new(r"C:\nowhere")).how.starts_with("Windows' own"));
    }
}
