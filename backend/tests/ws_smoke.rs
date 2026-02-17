use std::time::Duration;

use futures::{SinkExt, StreamExt};
use lerees::{
    api::router,
    config::{Config, LogKind, LogSource},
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
        ..Default::default()
    };

    let state = AppState::new(cfg).await.unwrap();
    let app = router(state);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let (mut ws, _) = connect_async(format!("ws://{}/ws/logs", addr)).await.unwrap();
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

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let (mut ws, _) = connect_async(format!("ws://{}/ws/logs", addr)).await.unwrap();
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
