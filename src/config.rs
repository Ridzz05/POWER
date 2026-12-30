//! Settings, read from `.env`.

use std::path::{Path, PathBuf};

use crate::lang;

pub struct Config {
    pub api_base: String,
    pub api_key: String,
    pub model: String,
    pub vision_model: String,
    /// Command line of a model server on this PC, started and stopped with Power.
    pub server: Option<String>,
}

/// The folder holding `.env` and `power.log`: the current one, else that of the program, else the project it was built from.
pub fn root() -> PathBuf {
    let here = std::env::current_dir().unwrap_or_default();
    // Beside the program: a copy of it on a PC where it was not built.
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_path_buf()));
    let project = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    [Some(here), beside].into_iter().flatten().find(|folder| folder.join(".env").is_file()).unwrap_or(project)
}

#[cfg(windows)]
/// Where the models, the voices and the installed copy are.
pub fn local() -> Result<PathBuf, String> {
    std::env::var("LOCALAPPDATA").map(PathBuf::from).map_err(|_| "LOCALAPPDATA is not set".into())
}

/// Write one of Power's own files whole or not at all: a power cut half way must not cost the reminders or the memory.
pub fn save(file: &str, text: &str) -> std::io::Result<()> {
    replace(&root().join(file), text)
}

fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, path)
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let file = root().join(".env");
        dotenvy::from_path(&file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
        let get = |name: &str| {
            std::env::var(name).ok().filter(|v| !v.trim().is_empty()).ok_or(format!("{name} is missing in {}", file.display()))
        };
        match get("POWER_LANGUAGE").as_deref() {
            Ok("id") => lang::speak_both(),
            Ok("zh") => lang::speak_chinese_too(),
            _ => {}
        }
        let model = get("POWER_MODEL")?;
        Ok(Self {
            // Model names differ between providers, so the default is the one known to exist.
            vision_model: get("POWER_VISION_MODEL").unwrap_or_else(|_| model.clone()),
            model,
            api_base: get("POWER_API_BASE")?.trim_end_matches('/').to_string(),
            api_key: get("POWER_API_KEY")?,
            server: get("POWER_SERVER").ok(),
        })
    }
}

#[cfg(not(windows))]
pub fn local() -> Result<PathBuf, String> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?);
    if cfg!(target_os = "macos") {
        return Ok(home.join("Library/Application Support"));
    }
    Ok(std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_replaced_whole() {
        let file = std::env::temp_dir().join(format!("power-save-{}.txt", std::process::id()));
        replace(&file, "a longer first text").unwrap();
        replace(&file, "second").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "second");
        assert!(!file.with_extension("txt.new").exists());
        std::fs::remove_file(file).unwrap();
    }
}

#[cfg(all(test, unix))]
mod unix_tests {
    #[test]
    fn data_folder_on_this_system() {
        let folder = super::local().unwrap();
        let expected = if cfg!(target_os = "macos") { "Library/Application Support" } else { ".local/share" };
        assert!(std::env::var_os("XDG_DATA_HOME").is_some() || folder.ends_with(expected), "{folder:?}");
    }
}
