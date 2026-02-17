use serde::Serialize;
use tokio::{net::TcpStream, time::Duration};
use url::Url;

use crate::config::{Config, DbTarget};

#[derive(Debug, Clone, Serialize)]
pub struct DbStatusResponse {
    pub enabled: bool,
    pub targets: Vec<DbTargetStatus>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DbTargetStatus {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub ok: bool,
    pub latency_ms: Option<u128>,
    pub error: Option<String>,
}

pub async fn check_db_status(cfg: &Config) -> DbStatusResponse {
    if !cfg.db.enabled {
        return DbStatusResponse {
            enabled: false,
            targets: vec![],
        };
    }

    let mut statuses = Vec::with_capacity(cfg.db.targets.len());
    for target in &cfg.db.targets {
        statuses.push(check_target(target).await);
    }

    DbStatusResponse {
        enabled: true,
        targets: statuses,
    }
}

async fn check_target(target: &DbTarget) -> DbTargetStatus {
    let kind = target.kind.to_lowercase();
    let Some(url) = std::env::var(&target.url_env_key).ok() else {
        return DbTargetStatus {
            name: target.name.clone(),
            kind: target.kind.clone(),
            ok: false,
            latency_ms: None,
            error: Some(format!("missing env var: {}", target.url_env_key)),
        };
    };

    let parsed = match Url::parse(&url) {
        Ok(parsed) => parsed,
        Err(err) => {
            return DbTargetStatus {
                name: target.name.clone(),
                kind: target.kind.clone(),
                ok: false,
                latency_ms: None,
                error: Some(format!("invalid URL in {}: {err}", target.url_env_key)),
            }
        }
    };

    let host = parsed.host_str().unwrap_or("127.0.0.1").to_string();
    let port = parsed.port().unwrap_or_else(|| default_port(&kind));

    let started = std::time::Instant::now();
    let check = tokio::time::timeout(
        Duration::from_millis(target.timeout_ms),
        TcpStream::connect((host.as_str(), port)),
    )
    .await;

    match check {
        Ok(Ok(_stream)) => DbTargetStatus {
            name: target.name.clone(),
            kind: target.kind.clone(),
            ok: true,
            latency_ms: Some(started.elapsed().as_millis()),
            error: None,
        },
        Ok(Err(err)) => DbTargetStatus {
            name: target.name.clone(),
            kind: target.kind.clone(),
            ok: false,
            latency_ms: Some(started.elapsed().as_millis()),
            error: Some(err.to_string()),
        },
        Err(_) => DbTargetStatus {
            name: target.name.clone(),
            kind: target.kind.clone(),
            ok: false,
            latency_ms: Some(started.elapsed().as_millis()),
            error: Some("connection timeout".to_string()),
        },
    }
}

fn default_port(kind: &str) -> u16 {
    match kind {
        "redis" => 6379,
        _ => 5432,
    }
}
