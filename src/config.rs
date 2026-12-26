use std::path::PathBuf;

pub struct Config {
    pub api_base: String,
    pub api_key: String,
    pub model: String,
    pub vision_model: String,
}

/// The folder holding `.env` and `power.log`: the current one, else the project the binary was built from.
pub fn root() -> PathBuf {
    let here = std::env::current_dir().unwrap_or_default();
    if here.join(".env").is_file() {
        here
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let file = root().join(".env");
        dotenvy::from_path(&file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
        let get = |name: &str| {
            std::env::var(name)
                .ok()
                .filter(|v| !v.trim().is_empty())
                .ok_or(format!("{name} is missing in {}", file.display()))
        };
        Ok(Self {
            api_base: get("POWER_API_BASE")?.trim_end_matches('/').to_string(),
            api_key: get("POWER_API_KEY")?,
            model: get("POWER_MODEL")?,
            vision_model: get("POWER_VISION_MODEL").unwrap_or_else(|_| "deepseek-v4.1-flash-1214-fast".into()),
        })
    }
}
