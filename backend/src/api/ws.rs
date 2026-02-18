use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::IntoResponse,
    routing::get,
    Router,
};
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio::{sync::mpsc, task::JoinHandle};

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/ws/logs", get(ws_logs))
}

async fn ws_logs(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(state, socket))
}

#[derive(Debug, Deserialize)]
struct SubscribeMessage {
    #[serde(rename = "type")]
    message_type: String,
    source: String,
}

#[derive(Debug, Serialize)]
struct ServerMessage<T: Serialize> {
    event: String,
    payload: T,
}

#[derive(Debug, Serialize)]
struct ErrorPayload {
    code: String,
    message: String,
}

async fn handle_socket(state: AppState, socket: WebSocket) {
    let (mut socket_tx, mut socket_rx) = socket.split();
    let (outgoing_tx, mut outgoing_rx) = mpsc::unbounded_channel::<String>();

    let writer: JoinHandle<()> = tokio::spawn(async move {
        while let Some(payload) = outgoing_rx.recv().await {
            if socket_tx.send(Message::Text(payload.into())).await.is_err() {
                break;
            }
        }
    });

    let mut stream_task: Option<JoinHandle<()>> = None;

    while let Some(frame) = socket_rx.next().await {
        let Ok(frame) = frame else {
            break;
        };

        let Message::Text(text) = frame else {
            if matches!(frame, Message::Close(_)) {
                break;
            }
            continue;
        };

        match parse_subscribe_message(&text) {
            Ok(sub) => {
                if sub.message_type != "subscribe" {
                    let _ = outgoing_tx.send(error_event(
                        "E_WS_UNSUPPORTED_TYPE",
                        "unsupported message type (expected subscribe)",
                    ));
                    continue;
                }

                if let Some(task) = stream_task.take() {
                    task.abort();
                }

                match state.logs_hub.subscribe(&sub.source).await {
                    Ok(subscription) => {
                        if subscription.dropped_oldest_total > 0 {
                            let dropped_event = serde_json::json!({
                                "event": "logs:dropped",
                                "payload": {
                                    "source": sub.source.clone(),
                                    "dropped": subscription.dropped_oldest_total,
                                    "policy": subscription.drop_policy,
                                    "scope": "ring_buffer"
                                }
                            })
                            .to_string();

                            if outgoing_tx.send(dropped_event).is_err() {
                                break;
                            }
                        }

                        for event in subscription.backlog {
                            let message = serde_json::json!({
                                "event": "logs:line",
                                "payload": event,
                            })
                            .to_string();

                            if outgoing_tx.send(message).is_err() {
                                break;
                            }
                        }

                        let outgoing = outgoing_tx.clone();
                        let source_name = sub.source.clone();
                        let drop_policy = subscription.drop_policy.to_string();
                        let mut receiver = subscription.receiver;

                        stream_task = Some(tokio::spawn(async move {
                            loop {
                                match receiver.recv().await {
                                    Ok(event) => {
                                        let message = serde_json::json!({
                                            "event": "logs:line",
                                            "payload": event,
                                        })
                                        .to_string();

                                        if outgoing.send(message).is_err() {
                                            break;
                                        }
                                    }
                                    Err(tokio::sync::broadcast::error::RecvError::Lagged(
                                        skipped,
                                    )) => {
                                        let dropped_event = serde_json::json!({
                                            "event": "logs:dropped",
                                            "payload": {
                                                "source": source_name.clone(),
                                                "dropped": skipped,
                                                "policy": drop_policy.clone(),
                                                "scope": "subscriber"
                                            }
                                        })
                                        .to_string();

                                        if outgoing.send(dropped_event).is_err() {
                                            break;
                                        }
                                    }
                                    Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                                        break;
                                    }
                                }
                            }
                        }));
                    }
                    Err(err) => {
                        let _ = outgoing_tx.send(error_event(err.code, &err.message));
                    }
                }
            }
            Err(_) => {
                let _ =
                    outgoing_tx.send(error_event("E_WS_BAD_PAYLOAD", "invalid websocket payload"));
            }
        }
    }

    if let Some(task) = stream_task {
        task.abort();
    }

    drop(outgoing_tx);
    let _ = writer.await;
}

fn error_event(code: &str, message: &str) -> String {
    let payload = ServerMessage {
        event: "error".to_string(),
        payload: ErrorPayload {
            code: code.to_string(),
            message: message.to_string(),
        },
    };

    serde_json::to_string(&payload).unwrap_or_else(|_| {
        r#"{"event":"error","payload":{"code":"E_WS_SERIALIZE","message":"failed to serialize error"}}"#
            .to_string()
    })
}

fn parse_subscribe_message(raw: &str) -> Result<SubscribeMessage, serde_json::Error> {
    serde_json::from_str(raw)
}

#[cfg(test)]
mod tests {
    use super::parse_subscribe_message;

    #[test]
    fn parse_subscribe_ok() {
        let parsed = parse_subscribe_message(r#"{"type":"subscribe","source":"api-log"}"#).unwrap();
        assert_eq!(parsed.message_type, "subscribe");
        assert_eq!(parsed.source, "api-log");
    }

    #[test]
    fn parse_subscribe_rejects_invalid_json() {
        assert!(parse_subscribe_message("not-json").is_err());
    }
}
