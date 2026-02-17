use std::{collections::BTreeMap, fs, path::Path};

use serde::Serialize;

use crate::{
    config::Config,
    error::AppError,
    security::mask::Masker,
};

#[derive(Debug, Clone, Serialize)]
pub struct EnvEntry {
    pub key: String,
    pub value: String,
}

pub fn collect_masked_env(cfg: &Config) -> Result<Vec<EnvEntry>, AppError> {
    let mut env_map: BTreeMap<String, String> = std::env::vars().collect();

    for file in &cfg.env.files {
        merge_env_file(&mut env_map, Path::new(file));
    }

    if !cfg.env.include_keys.is_empty() {
        env_map.retain(|k, _| cfg.env.include_keys.iter().any(|inc| inc == k));
    }

    if !cfg.env.exclude_keys.is_empty() {
        env_map.retain(|k, _| !cfg.env.exclude_keys.iter().any(|exc| exc == k));
    }

    let masker = Masker::from_patterns(&cfg.security.env_mask_patterns)?;
    let masked = masker.mask_env_map(env_map);

    Ok(masked
        .into_iter()
        .map(|(key, value)| EnvEntry { key, value })
        .collect())
}

fn merge_env_file(map: &mut BTreeMap<String, String>, path: &Path) {
    let Ok(contents) = fs::read_to_string(path) else {
        return;
    };

    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let mut split = trimmed.splitn(2, '=');
        let key = split.next().unwrap_or_default().trim();
        let value = split.next().unwrap_or_default().trim().trim_matches('"');

        if key.is_empty() {
            continue;
        }

        map.insert(key.to_string(), value.to_string());
    }
}
