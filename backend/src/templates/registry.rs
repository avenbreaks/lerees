use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateMeta {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub recommended: bool,
}

#[derive(Debug, Clone)]
pub struct TemplateEntry {
    pub meta: TemplateMeta,
    pub dir: PathBuf,
    pub config_path: PathBuf,
    pub readme_path: PathBuf,
}

pub fn resolve_templates_dir() -> Result<PathBuf> {
    if let Ok(env_dir) = std::env::var("LEREES_TEMPLATES_DIR") {
        let candidate = PathBuf::from(env_dir);
        if candidate.is_dir() {
            return Ok(candidate);
        }
    }

    let cwd = std::env::current_dir().context("failed to read current dir")?;
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

    let candidates = [
        cwd.join("templates"),
        cwd.join("../templates"),
        manifest.join("../templates"),
    ];

    for candidate in candidates {
        if candidate.is_dir() {
            return Ok(candidate);
        }
    }

    bail!("templates directory not found")
}

pub fn load_registry(root: &Path) -> Result<Vec<TemplateEntry>> {
    let mut entries = Vec::new();

    for entry in fs::read_dir(root)
        .with_context(|| format!("failed to read templates dir: {}", root.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let meta_path = path.join("meta.json");
        let config_path = path.join("lerees.config.yml");
        let readme_path = path.join("README.md");

        if !(meta_path.is_file() && config_path.is_file() && readme_path.is_file()) {
            continue;
        }

        let meta_raw = fs::read_to_string(&meta_path)
            .with_context(|| format!("failed reading {}", meta_path.display()))?;
        let meta: TemplateMeta = serde_json::from_str(&meta_raw)
            .with_context(|| format!("invalid meta.json: {}", meta_path.display()))?;

        entries.push(TemplateEntry {
            meta,
            dir: path,
            config_path,
            readme_path,
        });
    }

    entries.sort_by(|a, b| a.meta.id.cmp(&b.meta.id));

    let mut seen_ids = HashSet::new();
    for entry in &entries {
        if !seen_ids.insert(entry.meta.id.clone()) {
            bail!("duplicate template id: {}", entry.meta.id);
        }
    }

    Ok(entries)
}

pub fn find_template<'a>(entries: &'a [TemplateEntry], id: &str) -> Option<&'a TemplateEntry> {
    entries.iter().find(|entry| entry.meta.id == id)
}
