use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::{
    api::envelope::timestamp_now,
    config::{Config, LogKind, LogSource},
};

#[derive(Debug, Clone, Serialize)]
pub struct LogSourceSummary {
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogLineEvent {
    pub source: String,
    pub line: String,
    pub timestamp: String,
}

pub fn list_sources(cfg: &Config) -> Vec<LogSourceSummary> {
    cfg.logs
        .iter()
        .map(|source| LogSourceSummary {
            name: source.name.clone(),
            kind: match source.kind {
                LogKind::File => "file".to_string(),
                LogKind::Docker => "docker".to_string(),
                LogKind::Command => "command".to_string(),
            },
        })
        .collect()
}

pub fn find_source<'a>(cfg: &'a Config, source_name: &str) -> Option<&'a LogSource> {
    cfg.logs.iter().find(|source| source.name == source_name)
}

pub fn preview_source_lines(cfg: &Config, source_name: &str) -> Vec<LogLineEvent> {
    let Some(source) = find_source(cfg, source_name) else {
        return vec![];
    };

    match source.kind {
        LogKind::File => preview_file_source(cfg, source),
        LogKind::Docker => vec![LogLineEvent {
            source: source.name.clone(),
            line: format!(
                "docker source '{}' configured for container '{}' (streaming preview)",
                source.name,
                source.container.clone().unwrap_or_default()
            ),
            timestamp: timestamp_now(),
        }],
        LogKind::Command => vec![LogLineEvent {
            source: source.name.clone(),
            line: format!(
                "command source '{}' configured: {}",
                source.name,
                source.command.clone().unwrap_or_default()
            ),
            timestamp: timestamp_now(),
        }],
    }
}

fn preview_file_source(cfg: &Config, source: &LogSource) -> Vec<LogLineEvent> {
    let Some(path_raw) = source.path.as_deref() else {
        return vec![LogLineEvent {
            source: source.name.clone(),
            line: "file source path missing".to_string(),
            timestamp: timestamp_now(),
        }];
    };

    let project_root = cfg
        .security
        .project_root
        .as_deref()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let candidate = PathBuf::from(path_raw);

    if !is_under_root(&project_root, &candidate) {
        return vec![LogLineEvent {
            source: source.name.clone(),
            line: format!("file source denied by projectRoot boundary: {path_raw}"),
            timestamp: timestamp_now(),
        }];
    }

    let data = match fs::read_to_string(&candidate) {
        Ok(contents) => contents,
        Err(err) => {
            return vec![LogLineEvent {
                source: source.name.clone(),
                line: format!("failed to read file log '{}': {err}", candidate.display()),
                timestamp: timestamp_now(),
            }]
        }
    };

    let tail = source.tail.unwrap_or(source.max_lines).min(source.max_lines).max(1);
    let lines = data
        .lines()
        .rev()
        .take(tail)
        .map(|line| LogLineEvent {
            source: source.name.clone(),
            line: line.to_string(),
            timestamp: timestamp_now(),
        })
        .collect::<Vec<_>>();

    if lines.is_empty() {
        vec![LogLineEvent {
            source: source.name.clone(),
            line: "(no lines available)".to_string(),
            timestamp: timestamp_now(),
        }]
    } else {
        lines.into_iter().rev().collect()
    }
}

fn is_under_root(root: &Path, path: &Path) -> bool {
    let Ok(root) = fs::canonicalize(root) else {
        return true;
    };

    let resolved = if path.is_absolute() {
        fs::canonicalize(path)
    } else {
        fs::canonicalize(root.join(path))
    };

    match resolved {
        Ok(candidate) => candidate.starts_with(root),
        Err(_) => true,
    }
}
