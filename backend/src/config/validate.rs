use std::collections::HashSet;

use anyhow::{bail, Result};
use regex::Regex;

use super::{Config, LogKind};

pub fn validate(cfg: &Config) -> Result<()> {
    if cfg.project.name.trim().is_empty() {
        bail!("project.name cannot be empty")
    }

    let mut service_names = HashSet::new();
    for service in &cfg.services {
        if service.name.trim().is_empty() {
            bail!("service.name cannot be empty")
        }
        if !service_names.insert(service.name.to_lowercase()) {
            bail!("duplicate service name: {}", service.name)
        }
        if service.url.trim().is_empty() {
            bail!("service url cannot be empty: {}", service.name)
        }
        if service.health.interval_ms == 0 || service.health.timeout_ms == 0 {
            bail!(
                "service health intervalMs/timeoutMs must be > 0: {}",
                service.name
            )
        }
    }

    let mut action_ids = HashSet::new();
    for action in &cfg.actions {
        if action.id.trim().is_empty() {
            bail!("action.id cannot be empty")
        }
        if !action_ids.insert(action.id.to_lowercase()) {
            bail!("duplicate action id: {}", action.id)
        }
        if action.command.trim().is_empty() {
            bail!("action.command cannot be empty: {}", action.id)
        }
        if action.timeout_ms == 0 {
            bail!("action.timeoutMs must be > 0: {}", action.id)
        }
    }

    let mut log_names = HashSet::new();
    for source in &cfg.logs {
        if source.name.trim().is_empty() {
            bail!("log source name cannot be empty")
        }
        if !log_names.insert(source.name.to_lowercase()) {
            bail!("duplicate log source name: {}", source.name)
        }
        if source.max_lines == 0 || source.rate_limit_per_sec == 0 {
            bail!(
                "log source maxLines/rateLimitPerSec must be > 0: {}",
                source.name
            )
        }
        match source.kind {
            LogKind::File => {
                if source.path.as_deref().unwrap_or_default().trim().is_empty() {
                    bail!("log source file.path required: {}", source.name)
                }
            }
            LogKind::Docker => {
                if source
                    .container
                    .as_deref()
                    .unwrap_or_default()
                    .trim()
                    .is_empty()
                {
                    bail!("log source docker.container required: {}", source.name)
                }
            }
            LogKind::Command => {
                if source
                    .command
                    .as_deref()
                    .unwrap_or_default()
                    .trim()
                    .is_empty()
                {
                    bail!("log source command.command required: {}", source.name)
                }
            }
        }
    }

    if cfg.security.output_limits.max_bytes == 0 || cfg.security.output_limits.max_lines == 0 {
        bail!("security.outputLimits maxBytes/maxLines must be > 0")
    }

    for pattern in &cfg.security.env_mask_patterns {
        Regex::new(pattern)
            .map_err(|e| anyhow::anyhow!("invalid env mask regex {pattern}: {e}"))?;
    }

    let requires_command_runner = !cfg.actions.is_empty()
        || cfg
            .logs
            .iter()
            .any(|source| matches!(source.kind, LogKind::Command));
    if requires_command_runner && cfg.security.command_allowlist.is_empty() {
        bail!("security.commandAllowlist must not be empty when actions or command logs exist")
    }

    let mut db_target_names = HashSet::new();
    for target in &cfg.db.targets {
        if target.name.trim().is_empty() {
            bail!("db target name cannot be empty")
        }
        if !db_target_names.insert(target.name.to_lowercase()) {
            bail!("duplicate db target name: {}", target.name)
        }
        let kind = target.kind.trim().to_ascii_lowercase();
        if !matches!(kind.as_str(), "postgres" | "postgresql" | "redis") {
            bail!(
                "unsupported db target type for {}: {} (allowed: postgres, postgresql, redis)",
                target.name,
                target.kind
            )
        }
        if target.url_env_key.trim().is_empty() {
            bail!("db target urlEnvKey cannot be empty: {}", target.name)
        }
        if target.timeout_ms == 0 {
            bail!("db target timeoutMs must be > 0: {}", target.name)
        }
    }

    Ok(())
}
