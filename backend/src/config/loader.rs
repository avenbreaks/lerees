use std::{fs, path::Path};

use anyhow::{Context, Result};

use super::{validate::validate, Config};

pub fn load_from_file(path: &Path) -> Result<Config> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("failed to read config file: {}", path.display()))?;
    load_from_str(&raw)
}

pub fn load_from_str(raw: &str) -> Result<Config> {
    let cfg: Config = serde_yaml::from_str(raw).context("failed to parse yaml config")?;
    validate(&cfg)?;
    Ok(cfg)
}
