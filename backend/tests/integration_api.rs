use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use serde_json::json;
use tower::ServiceExt;

use lerees::{api::router, config::{Action, Config, LogKind, LogSource, SecurityConfig}, state::AppState};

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
    assert!(payload["data"]["meta"]["refreshCount"].as_u64().unwrap_or(0) >= 1);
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
    assert!(payload["data"]["meta"]["refreshCount"].as_u64().unwrap_or(0) >= 1);
    assert_eq!(payload["data"]["meta"]["stale"], false);
}
