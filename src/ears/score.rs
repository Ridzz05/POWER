//! `power score <folder>`: how well recordings of the owner's own voice are heard.

use std::path::Path;

use super::{resample, wav, Whisper};

/// Only the words count: whisper.cpp decides about capitals and punctuation by itself.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// Transcribe every `name.wav` in the folder and compare it with what `name.txt` says was spoken.
pub fn score(folder: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let mut recordings: Vec<_> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "wav")).collect();
    recordings.sort();
    recordings.retain(|path| {
        let written = path.with_extension("txt").is_file();
        if !written {
            println!("?  {} has no .txt with what was said", path.display());
        }
        written
    });
    if recordings.is_empty() {
        return Err("nothing to compare: put name.wav and name.txt, with the words spoken, in that folder".into());
    }
    let mut whisper = Whisper::start()?;
    let (all, mut right) = (recordings.len(), 0);
    for path in recordings {
        let said = std::fs::read_to_string(path.with_extension("txt")).map_err(|e| format!("{}: {e}", path.display()))?;
        let heard = wav::read(&path).and_then(|(samples, rate)| whisper.transcribe(&resample(&samples, rate), true));
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        match heard {
            Ok((heard, _)) if words(&heard) == words(&said) => {
                right += 1;
                println!("ok {name}: {}", said.trim());
            }
            Ok((heard, _)) => println!("!  {name}: said \"{}\", heard \"{}\"", said.trim(), heard.trim()),
            Err(e) => println!("!  {name}: {e}"),
        }
    }
    println!("{right} of {all} heard word for word");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capitals_and_punctuation_do_not_count() {
        assert_eq!(words("Hai, Power! Buka YouTube."), words("hai power buka youtube"));
        assert_ne!(words("buka tab baru"), words("buka tab"));
    }
}
