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

use crate::{agents::logs::preview_source_lines, state::AppState};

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

async fn handle_socket(state: AppState, mut socket: WebSocket) {
    while let Some(message) = socket.next().await {
        let Ok(Message::Text(text)) = message else {
            continue;
        };

        match parse_subscribe_message(&text) {
            Ok(sub) => {
                if sub.message_type != "subscribe" {
                    if send_error(
                        &mut socket,
                        "E_WS_UNSUPPORTED_TYPE",
                        "unsupported message type (expected subscribe)",
                    )
                    .await
                    .is_err()
                    {
                        break;
                    }
                    continue;
                }

                let source_exists = state.cfg.logs.iter().any(|source| source.name == sub.source);
                if !source_exists {
                    if send_error(&mut socket, "E_LOG_SOURCE_NOT_FOUND", "log source not found")
                        .await
                        .is_err()
                    {
                        break;
                    }
                    continue;
                }

                let lines = preview_source_lines(&state.cfg, &sub.source);
                for line in lines {
                    let body = serde_json::json!({
                        "event": "logs:line",
                        "payload": line,
                    });
                    if socket.send(Message::Text(body.to_string().into())).await.is_err() {
                        return;
                    }
                }
            }
            Err(_) => {
                if send_error(&mut socket, "E_WS_BAD_PAYLOAD", "invalid websocket payload")
                    .await
                    .is_err()
                {
                    break;
                }
            }
        }
    }
}

async fn send_error(socket: &mut WebSocket, code: &str, message: &str) -> Result<(), ()> {
    let payload = ServerMessage {
        event: "error".to_string(),
        payload: ErrorPayload {
            code: code.to_string(),
            message: message.to_string(),
        },
    };

    socket
        .send(Message::Text(
            serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string()).into(),
        ))
        .await
        .map_err(|_| ())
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
