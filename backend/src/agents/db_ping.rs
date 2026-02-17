use serde::Serialize;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{
        tcp::{OwnedReadHalf, OwnedWriteHalf},
        TcpStream,
    },
    time::Duration,
};
use tokio_postgres::NoTls;
use tracing::debug;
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
    let Some(url) = std::env::var(&target.url_env_key).ok() else {
        return DbTargetStatus {
            name: target.name.clone(),
            kind: target.kind.clone(),
            ok: false,
            latency_ms: None,
            error: Some(format!("missing env var: {}", target.url_env_key)),
        };
    };

    let kind = normalize_kind(&target.kind);
    let started = std::time::Instant::now();
    let result = match kind.as_str() {
        "postgres" => check_postgres_target(&url, target.timeout_ms).await,
        "redis" => check_redis_target(&url, target.timeout_ms).await,
        _ => Err(format!("unsupported db type: {}", target.kind)),
    };

    match result {
        Ok(()) => DbTargetStatus {
            name: target.name.clone(),
            kind: target.kind.clone(),
            ok: true,
            latency_ms: Some(started.elapsed().as_millis()),
            error: None,
        },
        Err(err) => DbTargetStatus {
            name: target.name.clone(),
            kind: target.kind.clone(),
            ok: false,
            latency_ms: Some(started.elapsed().as_millis()),
            error: Some(err),
        },
    }
}

fn normalize_kind(kind: &str) -> String {
    let normalized = kind.trim().to_ascii_lowercase();
    if normalized == "postgresql" {
        "postgres".to_string()
    } else {
        normalized
    }
}

async fn check_postgres_target(url: &str, timeout_ms: u64) -> Result<(), String> {
    let timeout = Duration::from_millis(timeout_ms);
    let (client, connection) = tokio::time::timeout(timeout, tokio_postgres::connect(url, NoTls))
        .await
        .map_err(|_| "postgres connect timeout".to_string())?
        .map_err(|e| format!("postgres connect error: {e}"))?;

    let connection_task = tokio::spawn(async move {
        if let Err(err) = connection.await {
            debug!(error = %err, "postgres connection task ended with error");
        }
    });

    let query = tokio::time::timeout(timeout, client.simple_query("SELECT 1"))
        .await
        .map_err(|_| "postgres query timeout".to_string())?
        .map_err(|e| format!("postgres query error: {e}"));

    connection_task.abort();
    let _ = connection_task.await;

    query.map(|_| ())
}

async fn check_redis_target(url: &str, timeout_ms: u64) -> Result<(), String> {
    let parsed = Url::parse(url).map_err(|e| format!("invalid redis URL: {e}"))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| "redis URL host is missing".to_string())?;
    let port = parsed.port().unwrap_or(6379);
    let timeout = Duration::from_millis(timeout_ms);

    let stream = tokio::time::timeout(timeout, TcpStream::connect((host, port)))
        .await
        .map_err(|_| "redis connect timeout".to_string())?
        .map_err(|e| format!("redis connect error: {e}"))?;

    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);

    if let Some(password) = parsed.password() {
        let mut auth_parts = vec!["AUTH".to_string()];
        if !parsed.username().is_empty() {
            auth_parts.push(parsed.username().to_string());
        }
        auth_parts.push(password.to_string());

        let reply = send_redis_command(&mut reader, &mut write_half, &auth_parts, timeout).await?;
        if !reply.starts_with("+OK") {
            return Err(format!("redis auth failed: {reply}"));
        }
    }

    let ping_reply = send_redis_command(
        &mut reader,
        &mut write_half,
        &["PING".to_string()],
        timeout,
    )
    .await?;

    evaluate_redis_ping_reply(&ping_reply)
}

async fn send_redis_command(
    reader: &mut BufReader<OwnedReadHalf>,
    writer: &mut OwnedWriteHalf,
    parts: &[String],
    timeout: Duration,
) -> Result<String, String> {
    let frame = encode_resp_command(parts);
    tokio::time::timeout(timeout, writer.write_all(&frame))
        .await
        .map_err(|_| "redis write timeout".to_string())?
        .map_err(|e| format!("redis write error: {e}"))?;

    tokio::time::timeout(timeout, writer.flush())
        .await
        .map_err(|_| "redis flush timeout".to_string())?
        .map_err(|e| format!("redis flush error: {e}"))?;

    let mut response = Vec::new();
    let bytes_read = tokio::time::timeout(timeout, reader.read_until(b'\n', &mut response))
        .await
        .map_err(|_| "redis read timeout".to_string())?
        .map_err(|e| format!("redis read error: {e}"))?;

    if bytes_read == 0 {
        return Err("redis connection closed".to_string());
    }

    Ok(String::from_utf8_lossy(&response).trim_end().to_string())
}

fn encode_resp_command(parts: &[String]) -> Vec<u8> {
    let mut payload = format!("*{}\r\n", parts.len()).into_bytes();
    for part in parts {
        payload.extend_from_slice(format!("${}\r\n", part.as_bytes().len()).as_bytes());
        payload.extend_from_slice(part.as_bytes());
        payload.extend_from_slice(b"\r\n");
    }
    payload
}

fn evaluate_redis_ping_reply(reply: &str) -> Result<(), String> {
    if reply.starts_with("+PONG") {
        return Ok(());
    }

    if reply.starts_with("-NOAUTH") {
        return Err("redis requires AUTH (set password in URL env value)".to_string());
    }

    if reply.starts_with('-') {
        return Err(format!("redis ping error: {reply}"));
    }

    Err(format!("unexpected redis response: {reply}"))
}

#[cfg(test)]
mod tests {
    use super::{encode_resp_command, evaluate_redis_ping_reply, normalize_kind};

    #[test]
    fn normalize_kind_maps_postgresql_alias() {
        assert_eq!(normalize_kind("postgresql"), "postgres");
        assert_eq!(normalize_kind("POSTGRES"), "postgres");
        assert_eq!(normalize_kind(" redis "), "redis");
    }

    #[test]
    fn encode_resp_command_for_ping() {
        let encoded = encode_resp_command(&["PING".to_string()]);
        assert_eq!(encoded, b"*1\r\n$4\r\nPING\r\n");
    }

    #[test]
    fn redis_ping_accepts_pong() {
        assert!(evaluate_redis_ping_reply("+PONG").is_ok());
    }

    #[test]
    fn redis_ping_rejects_noauth() {
        let err = evaluate_redis_ping_reply("-NOAUTH Authentication required.").unwrap_err();
        assert!(err.contains("requires AUTH"));
    }
}
