use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{bail, Context, Result};

use crate::{
    config::load_from_str,
    templates::registry::{find_template, load_registry, resolve_templates_dir},
};

pub fn install_template(
    template_id: &str,
    project_name: Option<&str>,
    output_dir: &Path,
) -> Result<PathBuf> {
    let templates_dir = resolve_templates_dir()?;
    let registry = load_registry(&templates_dir)?;
    let template = find_template(&registry, template_id)
        .ok_or_else(|| anyhow::anyhow!("template not found: {template_id}"))?;

    let raw_cfg = fs::read_to_string(&template.config_path).with_context(|| {
        format!(
            "failed reading template config: {}",
            template.config_path.display()
        )
    })?;

    let name = project_name
        .map(ToString::to_string)
        .or_else(|| {
            std::env::current_dir()
                .ok()
                .and_then(|dir| dir.file_name().map(|s| s.to_string_lossy().to_string()))
        })
        .unwrap_or_else(|| "my-app".to_string());

    let rendered = raw_cfg.replace("{{PROJECT_NAME}}", &name);
    load_from_str(&rendered).context("rendered template config failed validation")?;

    let out_path = output_dir.join("lerees.config.yml");
    if out_path.exists() {
        bail!("output already exists: {}", out_path.display());
    }

    fs::write(&out_path, rendered)
        .with_context(|| format!("failed writing {}", out_path.display()))?;

    Ok(out_path)
}
