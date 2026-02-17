use std::time::Duration;

use futures::{SinkExt, StreamExt};
use lerees::{
    api::router,
    config::{Config, LogKind, LogSource, SecurityConfig},
    state::AppState,
};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message};

#[tokio::test]
async fn ws_logs_subscribe_valid_source_receives_line_event() {
    let cfg = Config {
        logs: vec![LogSource {
            name: "demo".to_string(),
            kind: LogKind::Command,
            command: Some("echo demo".to_string()),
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

    let Some(listener) = bind_test_listener().await else {
        return;
    };
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let (mut ws, _) = connect_async(format!("ws://{}/ws/logs", addr))
        .await
        .unwrap();
    ws.send(Message::Text(
        r#"{"type":"subscribe","source":"demo"}"#.to_string().into(),
    ))
    .await
    .unwrap();

    let reply = tokio::time::timeout(Duration::from_secs(2), ws.next())
        .await
        .expect("timed out waiting websocket reply")
        .expect("stream closed")
        .expect("websocket error");

    match reply {
        Message::Text(text) => {
            let payload: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(payload["event"], "logs:line");
            assert_eq!(payload["payload"]["source"], "demo");
        }
        _ => panic!("unexpected ws frame type"),
    }

    server.abort();
}

#[tokio::test]
async fn ws_logs_invalid_source_returns_error_event() {
    let state = AppState::new(Config::default()).await.unwrap();
    let app = router(state);

    let Some(listener) = bind_test_listener().await else {
        return;
    };
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let (mut ws, _) = connect_async(format!("ws://{}/ws/logs", addr))
        .await
        .unwrap();
    ws.send(Message::Text(
        r#"{"type":"subscribe","source":"missing"}"#.to_string().into(),
    ))
    .await
    .unwrap();

    let reply = tokio::time::timeout(Duration::from_secs(2), ws.next())
        .await
        .expect("timed out waiting websocket reply")
        .expect("stream closed")
        .expect("websocket error");

    match reply {
        Message::Text(text) => {
            let payload: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(payload["event"], "error");
            assert_eq!(payload["payload"]["code"], "E_LOG_SOURCE_NOT_FOUND");
        }
        _ => panic!("unexpected ws frame type"),
    }

    server.abort();
}

#[tokio::test]
async fn ws_logs_reports_ring_buffer_drops_for_new_subscriber() {
    if !binary_exists("seq").await {
        eprintln!("skipping ws_smoke test: 'seq' binary not found");
        return;
    }

    let cfg = Config {
        logs: vec![LogSource {
            name: "burst".to_string(),
            kind: LogKind::Command,
            command: Some("seq 1 800".to_string()),
            max_lines: 2,
            rate_limit_per_sec: 2_000,
            follow: true,
            ..Default::default()
        }],
        security: SecurityConfig {
            command_allowlist: vec!["seq".to_string()],
            ..Default::default()
        },
        ..Default::default()
    };

    let state = AppState::new(cfg).await.unwrap();
    let app = router(state);

    let Some(listener) = bind_test_listener().await else {
        return;
    };
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let (mut ws_one, _) = connect_async(format!("ws://{}/ws/logs", addr))
        .await
        .unwrap();
    ws_one
        .send(Message::Text(
            r#"{"type":"subscribe","source":"burst"}"#.to_string().into(),
        ))
        .await
        .unwrap();

    for _ in 0..6 {
        let _ = tokio::time::timeout(Duration::from_secs(2), ws_one.next())
            .await
            .ok();
    }

    tokio::time::sleep(Duration::from_millis(250)).await;

    let (mut ws_two, _) = connect_async(format!("ws://{}/ws/logs", addr))
        .await
        .unwrap();
    ws_two
        .send(Message::Text(
            r#"{"type":"subscribe","source":"burst"}"#.to_string().into(),
        ))
        .await
        .unwrap();

    let mut found_dropped_event = false;
    for _ in 0..10 {
        let reply = tokio::time::timeout(Duration::from_secs(2), ws_two.next())
            .await
            .expect("timed out waiting websocket reply")
            .expect("stream closed")
            .expect("websocket error");

        if let Message::Text(text) = reply {
            let payload: serde_json::Value = serde_json::from_str(&text).unwrap();
            if payload["event"] == "logs:dropped" {
                assert_eq!(payload["payload"]["source"], "burst");
                assert_eq!(payload["payload"]["scope"], "ring_buffer");
                assert!(
                    payload["payload"]["dropped"].as_u64().unwrap_or(0) > 0,
                    "expected dropped count > 0"
                );
                found_dropped_event = true;
                break;
            }
        }
    }

    assert!(found_dropped_event, "expected logs:dropped event for second subscriber");

    server.abort();
}

async fn bind_test_listener() -> Option<TcpListener> {
    match TcpListener::bind("127.0.0.1:0").await {
        Ok(listener) => Some(listener),
        Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
            eprintln!("skipping ws_smoke test: cannot bind local TCP listener ({err})");
            None
        }
        Err(err) => panic!("failed to bind local TCP listener for ws_smoke: {err}"),
    }
}

async fn binary_exists(bin: &str) -> bool {
    tokio::process::Command::new(bin)
        .arg("--version")
        .output()
        .await
        .is_ok()
}
