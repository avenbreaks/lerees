use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::{
    io::AsyncWriteExt,
    net::TcpListener,
};
use tower::ServiceExt;

use lerees::{
    api::router,
    config::{Action, Config, DbConfig, DbTarget, LogKind, LogSource, SecurityConfig},
    state::AppState,
};

#[tokio::test]
async fn ping_endpoint_returns_ok_envelope() {
    let state = AppState::new(Config::default()).await.unwrap();
    let app = router(state);

    let req = Request::builder()
        .method("GET")
        .uri("/api/ping")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(payload["ok"], true);
    assert_eq!(payload["data"]["pong"], true);
}

#[tokio::test]
async fn action_run_returns_output() {
    let cfg = Config {
        actions: vec![Action {
            id: "hello".to_string(),
            label: "Hello".to_string(),
            command: "echo hello".to_string(),
            confirm: false,
            timeout_ms: 5_000,
        }],
        logs: vec![LogSource {
            name: "demo".to_string(),
            kind: LogKind::Command,
            command: Some("echo hi".to_string()),
            ..Default::default()
        }],
        security: SecurityConfig {
            command_allowlist: vec!["echo".to_string()],
            ..Default::default()
        },
        ..Default::default()
    };

    let state = AppState::new(cfg).await.unwrap();
    let app = router(state);

    let req = Request::builder()
        .method("POST")
        .uri("/api/actions/hello/run")
        .header("content-type", "application/json")
        .body(Body::from(json!({"confirmed": false}).to_string()))
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(payload["ok"], true);
    assert_eq!(payload["data"]["exitCode"], 0);
}

#[tokio::test]
async fn db_status_disabled_returns_disabled_payload() {
    let state = AppState::new(Config::default()).await.unwrap();
    let app = router(state);

    let req = Request::builder()
        .method("GET")
        .uri("/api/db/status")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(payload["ok"], true);
    assert_eq!(payload["data"]["enabled"], false);
}

#[tokio::test]
async fn services_status_returns_cache_metadata() {
    let state = AppState::new(Config::default()).await.unwrap();
    let app = router(state);

    let req = Request::builder()
        .method("GET")
        .uri("/api/services/status")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(payload["ok"], true);
    assert_eq!(payload["data"]["meta"]["lastRefreshSource"], "on_demand");
    assert!(
        payload["data"]["meta"]["refreshCount"]
            .as_u64()
            .unwrap_or(0)
            >= 1
    );
    assert_eq!(payload["data"]["meta"]["stale"], false);
}

#[tokio::test]
async fn services_status_refresh_marks_manual_source() {
    let state = AppState::new(Config::default()).await.unwrap();
    let app = router(state);

    let req = Request::builder()
        .method("POST")
        .uri("/api/services/status/refresh")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(payload["ok"], true);
    assert_eq!(payload["data"]["meta"]["lastRefreshSource"], "manual");
    assert!(
        payload["data"]["meta"]["refreshCount"]
            .as_u64()
            .unwrap_or(0)
            >= 1
    );
    assert_eq!(payload["data"]["meta"]["stale"], false);
}

#[tokio::test]
async fn db_status_redis_protocol_ping_success() {
    let Some((addr, server)) = spawn_mock_redis(RedisMockMode::Pong).await else {
        return;
    };

    let env_key = unique_env_key("REDIS_URL_OK");
    std::env::set_var(&env_key, format!("redis://{addr}"));

    let state = AppState::new(config_with_db_target("redis", &env_key, 500))
        .await
        .unwrap();
    let app = router(state);

    let req = Request::builder()
        .method("GET")
        .uri("/api/db/status")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(payload["ok"], true);
    assert_eq!(payload["data"]["enabled"], true);
    assert_eq!(payload["data"]["targets"][0]["ok"], true);
    assert_eq!(payload["data"]["targets"][0]["type"], "redis");

    std::env::remove_var(env_key);
    server.abort();
}

#[tokio::test]
async fn db_status_redis_protocol_noauth_is_reported() {
    let Some((addr, server)) = spawn_mock_redis(RedisMockMode::NoAuth).await else {
        return;
    };

    let env_key = unique_env_key("REDIS_URL_NOAUTH");
    std::env::set_var(&env_key, format!("redis://{addr}"));

    let state = AppState::new(config_with_db_target("redis", &env_key, 500))
        .await
        .unwrap();
    let app = router(state);

    let req = Request::builder()
        .method("GET")
        .uri("/api/db/status")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(payload["ok"], true);
    assert_eq!(payload["data"]["targets"][0]["ok"], false);
    assert!(
        payload["data"]["targets"][0]["error"]
            .as_str()
            .unwrap_or_default()
            .contains("requires AUTH")
    );

    std::env::remove_var(env_key);
    server.abort();
}

#[tokio::test]
async fn db_status_redis_protocol_timeout_is_reported() {
    let Some((addr, server)) = spawn_mock_redis(RedisMockMode::Silent).await else {
        return;
    };

    let env_key = unique_env_key("REDIS_URL_TIMEOUT");
    std::env::set_var(&env_key, format!("redis://{addr}"));

    let state = AppState::new(config_with_db_target("redis", &env_key, 120))
        .await
        .unwrap();
    let app = router(state);

    let req = Request::builder()
        .method("GET")
        .uri("/api/db/status")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(payload["ok"], true);
    assert_eq!(payload["data"]["targets"][0]["ok"], false);
    assert!(
        payload["data"]["targets"][0]["error"]
            .as_str()
            .unwrap_or_default()
            .contains("timeout")
    );

    std::env::remove_var(env_key);
    server.abort();
}

#[tokio::test]
async fn db_status_postgres_protocol_timeout_is_reported() {
    let Some((addr, server)) = spawn_silent_tcp_server().await else {
        return;
    };

    let env_key = unique_env_key("POSTGRES_URL_TIMEOUT");
    std::env::set_var(
        &env_key,
        format!("postgres://user:pass@{addr}/demo?connect_timeout=1"),
    );

    let state = AppState::new(config_with_db_target("postgres", &env_key, 120))
        .await
        .unwrap();
    let app = router(state);

    let req = Request::builder()
        .method("GET")
        .uri("/api/db/status")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(payload["ok"], true);
    assert_eq!(payload["data"]["targets"][0]["ok"], false);
    assert!(
        payload["data"]["targets"][0]["error"]
            .as_str()
            .unwrap_or_default()
            .contains("timeout")
    );

    std::env::remove_var(env_key);
    server.abort();
}

#[derive(Clone, Copy)]
enum RedisMockMode {
    Pong,
    NoAuth,
    Silent,
}

async fn spawn_mock_redis(mode: RedisMockMode) -> Option<(std::net::SocketAddr, tokio::task::JoinHandle<()>)> {
    let listener = bind_test_listener().await?;
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        if let Ok((mut stream, _)) = listener.accept().await {
            let response = match mode {
                RedisMockMode::Pong => Some(b"+PONG\r\n".as_slice()),
                RedisMockMode::NoAuth => Some(b"-NOAUTH Authentication required.\r\n".as_slice()),
                RedisMockMode::Silent => None,
            };

            if let Some(payload) = response {
                let _ = stream.write_all(payload).await;
            } else {
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
        }
    });

    Some((addr, server))
}

async fn spawn_silent_tcp_server() -> Option<(std::net::SocketAddr, tokio::task::JoinHandle<()>)> {
    let listener = bind_test_listener().await?;
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        if let Ok((_stream, _)) = listener.accept().await {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
    });

    Some((addr, server))
}

async fn bind_test_listener() -> Option<TcpListener> {
    match TcpListener::bind("127.0.0.1:0").await {
        Ok(listener) => Some(listener),
        Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
            eprintln!("skipping integration_api test: cannot bind local TCP listener ({err})");
            None
        }
        Err(err) => panic!("failed to bind local TCP listener: {err}"),
    }
}

fn config_with_db_target(kind: &str, url_env_key: &str, timeout_ms: u64) -> Config {
    Config {
        db: DbConfig {
            enabled: true,
            targets: vec![DbTarget {
                name: "main".to_string(),
                kind: kind.to_string(),
                url_env_key: url_env_key.to_string(),
                timeout_ms,
            }],
        },
        ..Default::default()
    }
}

fn unique_env_key(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}_{}", prefix, nanos)
}
