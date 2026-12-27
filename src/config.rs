//! Settings, read from `.env`.

use std::path::PathBuf;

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
