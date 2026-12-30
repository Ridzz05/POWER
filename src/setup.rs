//! `power setup`: download what speech needs and is not there yet, from where it is published, and check each file.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

use ring::digest::{Context, SHA256};

use crate::{config, ears, tools};

struct Part {
    what: &'static str,
    url: &'static str,
    /// As published by GitHub and Hugging Face.
    sha256: &'static str,
    megabytes: u64,
    /// Where it is put, under `%LOCALAPPDATA%`: the file itself, or the folder it is unpacked to.
    to: &'static str,
    unpacked: bool,
}

const SERVER: Part = Part {
    what: "whisper.cpp for NVIDIA cards",
    url: "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-win-cuda-12.4.0-x64.zip",
    sha256: "34f872ce724ca1ff0a4afca481853e5ee74250f8cb22153e499f953562846039",
    megabytes: 736,
    to: "power-whisper/bin",
    unpacked: true,
};
const TURBO: Part = Part {
    what: "speech model, 0.9 GB of GPU memory",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin",
    sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
    megabytes: 574,
    to: "power-whisper/models/ggml-large-v3-turbo-q5_0.bin",
    unpacked: false,
};
const LARGE: Part = Part {
    what: "larger speech model, 1.7 GB of GPU memory",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-q5_0.bin",
    sha256: "d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1",
    megabytes: 1081,
    to: "power-whisper/models/ggml-large-v3-q5_0.bin",
    unpacked: false,
};
const TURN: Part = Part {
    what: "Smart Turn, which hears whether a sentence was finished",
    url: "https://huggingface.co/pipecat-ai/smart-turn-v3/resolve/main/smart-turn-v3.2-cpu.onnx",
    sha256: "2bb026316b14a660486a75b1733cd3fbab8c2fd0314dc9af7be49f8cca967e4f",
    megabytes: 9,
    to: "power-whisper/models/smart-turn-v3.2-cpu.onnx",
    unpacked: false,
};
const VOICE: Part = Part {
    what: "Supertonic, the voice",
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/sherpa-onnx-supertonic-3-tts-int8-2026-05-11.tar.bz2",
    sha256: "82fa96f91c4ef8abaae3a14a3f4153facf88bed821d1f7331cec2700f432c427",
    megabytes: 129,
    to: "power-voice",
    unpacked: true,
};

/// whisper.cpp publishes no server for macOS, and Homebrew's leaves it out, so a Mac builds its own.
const SOURCE: Part = Part {
    what: "whisper.cpp source, built here for Apple's graphics chip",
    url: "https://github.com/ggml-org/whisper.cpp/archive/refs/tags/v1.9.6.tar.gz",
    sha256: "7ab15dc88022d2425ad94dcffd8abbf1b6d7018089b4e48d6b40780738e0b445",
    megabytes: 10,
    to: "power-whisper/src",
    unpacked: true,
};
const POCKET: Part = Part {
    what: "Pocket TTS, the English voice",
    url: "https://github.com/kyutai-labs/pocket-tts/releases/download/v4.0.2/pocket-tts-4.0.1-aarch64-apple-darwin.tar.gz",
    sha256: "49136e651701f95d086f34de2c92e3708df884bd5c9607f3f56bfef786c77ba2",
    megabytes: 8,
    to: "power-voice/pocket",
    unpacked: true,
};

/// Only for `power learn`, so it is not part of the setup.
const SPEAKER: Part = Part {
    what: "model that tells voices apart",
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/nemo_en_titanet_small.onnx",
    sha256: "ad4a1802485d8b34c722d2a9d04249662f2ece5d28a7a039063ca22f515a789e",
    megabytes: 40,
    to: "power-voice/nemo_en_titanet_small.onnx",
    unpacked: false,
};

/// The model that tells voices apart, downloaded the first time.
pub fn speaker_model() -> Result<PathBuf, String> {
    let local = config::local()?;
    let path = local.join(SPEAKER.to);
    if !path.is_file() {
        println!("{} ({} MB)", SPEAKER.what, SPEAKER.megabytes);
        fetch(&SPEAKER, &local)?;
    }
    Ok(path)
}

/// What is not there yet. One speech model is enough, unless the larger one is asked for.
fn missing(local: &Path, large: bool, mac: bool) -> Vec<Part> {
    let (server, model) = ears::whisper_files(&local.join("power-whisper"));
    let mut parts = Vec::new();
    if !server.is_file() {
        parts.push(if mac { SOURCE } else { SERVER });
    }
    if large && !local.join(LARGE.to).is_file() {
        parts.push(LARGE);
    } else if !model.is_file() {
        parts.push(TURBO);
    }
    if !local.join(TURN.to).is_file() {
        parts.push(TURN);
    }
    if !local.join("power-voice/sherpa-onnx-supertonic-3-tts-int8-2026-05-11/voice.bin").is_file() {
        parts.push(VOICE);
    }
    if mac && !local.join(POCKET.to).join("pocket-tts-4.0.1-aarch64-apple-darwin/pocket-tts").is_file() {
        parts.push(POCKET);
    }
    parts
}

/// Copy everything to `to`, telling how far it is, and return the SHA-256 of it.
fn copy(from: &mut dyn Read, to: &mut dyn Write, megabytes: u64) -> std::io::Result<String> {
    let (mut hash, mut buffer, mut done, mut told) = (Context::new(&SHA256), vec![0; 1 << 16], 0, 0);
    loop {
        let n = from.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
        to.write_all(&buffer[..n])?;
        done += n as u64;
        let percent = (done / 10_000 / megabytes.max(1)).min(100);
        if percent >= told + 10 {
            told = percent - percent % 10;
            println!("  {told} %");
        }
    }
    to.flush()?;
    Ok(hash.finish().as_ref().iter().map(|b| format!("{b:02x}")).collect())
}

fn fetch(part: &Part, local: &Path) -> Result<(), String> {
    let place = local.join(part.to);
    let folder = if part.unpacked { place.clone() } else { place.parent().unwrap_or(local).to_path_buf() };
    fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    // Only a whole and checked file gets its real name, so that a broken download is never used.
    let name = part.url.rsplit('/').next().unwrap_or_default();
    let partial = folder.join(format!("{name}.part"));
    let done = download(part, &partial).and_then(|()| {
        if part.unpacked {
            unpack(&partial, &folder)
        } else {
            fs::rename(&partial, &place).map_err(|e| format!("{}: {e}", place.display()))
        }
    });
    let _ = fs::remove_file(&partial);
    done
}

fn download(part: &Part, to: &Path) -> Result<(), String> {
    let mut file = File::create(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let mut reply = ureq::get(part.url).call().map_err(|e| format!("{}: {e}", part.url))?;
    let found = copy(&mut reply.body_mut().as_reader(), &mut file, part.megabytes).map_err(|e| format!("{}: {e}", part.url))?;
    if found != part.sha256 {
        return Err(format!("{} is not the file that was published; it was thrown away", part.url));
    }
    Ok(())
}

/// With the system's `tar`; the one that comes with Windows reads zip files as well.
fn unpack(archive: &Path, folder: &Path) -> Result<(), String> {
    let tar = match cfg!(windows) {
        true => PathBuf::from(std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into())).join(r"System32\tar.exe"),
        false => "tar".into(),
    };
    let done = Command::new(tar).arg("-xf").arg(archive).arg("-C").arg(folder).output().map_err(|e| format!("tar: {e}"))?;
    match done.status.success() {
        true => Ok(()),
        false => Err(format!("{} was not unpacked: {}", archive.display(), String::from_utf8_lossy(&done.stderr).trim())),
    }
}

/// Run CMake, whose own output tells how far it is.
fn cmake(command: &mut Command) -> Result<(), String> {
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("whisper.cpp was not built: cmake ended with {status}")),
        Err(e) => Err(format!("building whisper.cpp needs CMake ({e}): run `brew install cmake`, then `power setup` again")),
    }
}

fn build_server(local: &Path) -> Result<(), String> {
    let source = local.join(SOURCE.to).join("whisper.cpp-1.9.6");
    let build = source.join("build");
    // Static, so that the one program can be moved out of the build folder.
    cmake(
        Command::new("cmake")
            .arg("-S")
            .arg(&source)
            .arg("-B")
            .arg(&build)
            .args(["-DCMAKE_BUILD_TYPE=Release", "-DBUILD_SHARED_LIBS=OFF", "-DWHISPER_BUILD_TESTS=OFF"]),
    )?;
    cmake(Command::new("cmake").arg("--build").arg(&build).args(["--target", "whisper-server", "--parallel"]))?;
    let bin = local.join("power-whisper/bin");
    fs::create_dir_all(&bin)
        .and_then(|()| fs::copy(build.join("bin/whisper-server"), bin.join("whisper-server")))
        .map(drop)
        .map_err(|e| format!("{}: {e}", bin.display()))
}

pub fn run(large: bool, ask: impl Fn(&str) -> Option<String>) -> Result<(), String> {
    // shortcut: Linux has no list yet; Task 6 of the macOS plan adds it.
    #[cfg(not(any(windows, target_os = "macos")))]
    return Err(crate::system::unavailable());
    let local = config::local()?;
    let parts = missing(&local, large, cfg!(target_os = "macos"));
    if parts.is_empty() {
        println!("Everything speech needs is installed. `power status` tells the rest.");
        return Ok(());
    }
    for part in &parts {
        println!("{:>5} MB  {}\n          {}", part.megabytes, part.what, part.url);
    }
    let all: u64 = parts.iter().map(|p| p.megabytes).sum();
    if !ask(&format!("Download these {all} MB to {}? (yes/no) ", local.display())).is_some_and(|a| tools::is_yes(&a)) {
        return Err("nothing was downloaded".into());
    }
    let build = parts.iter().any(|p| p.url == SOURCE.url);
    if build {
        cmake(Command::new("cmake").arg("--version"))?; // told now, not after the download
    }
    for part in &parts {
        println!("{}", part.what);
        fetch(part, &local)?;
    }
    if build {
        build_server(&local)?;
    }
    println!("Done.");
    if !config::root().join(".env").is_file() {
        println!("Next: copy .env.example to .env, fill it in, and run `power status`.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_missing_is_downloaded() {
        let local = std::env::temp_dir().join(format!("power-setup-{}", std::process::id()));
        let names = |large| missing(&local, large, false).iter().map(|p| p.megabytes).collect::<Vec<_>>();
        assert_eq!(names(false), [736, 574, 9, 129]);
        assert_eq!(names(true), [736, 1081, 9, 129]);
        let model = local.join(TURBO.to);
        fs::create_dir_all(model.parent().unwrap()).unwrap();
        fs::write(&model, "x").unwrap();
        assert_eq!(names(false), [736, 9, 129]);
        assert_eq!(names(true), [736, 1081, 9, 129]);
        fs::remove_dir_all(&local).unwrap();
    }

    #[test]
    fn what_a_mac_downloads() {
        let parts = missing(&std::env::temp_dir().join("power-setup-nothing-here"), false, true);
        assert_eq!(parts.iter().map(|p| p.megabytes).collect::<Vec<_>>(), [10, 574, 9, 129, 8]);
        assert!(parts.iter().all(|p| !p.url.contains("cuda") && p.sha256.len() == 64), "a list for NVIDIA, or a short hash");
    }

    #[test]
    fn a_download_is_copied_whole_and_hashed() {
        let mut copied = Vec::new();
        let hash = copy(&mut "abc".as_bytes(), &mut copied, 0).unwrap();
        assert_eq!(copied, b"abc");
        assert_eq!(hash, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
