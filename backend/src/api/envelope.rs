use axum::Json;
use serde::Serialize;
use time::format_description::well_known::Rfc3339;

#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
    pub details: serde_json::Value,
}

#[derive(Debug, Serialize)]
pub struct Envelope<T: Serialize> {
    pub ok: bool,
    pub timestamp: String,
    pub data: Option<T>,
    pub error: Option<ErrorBody>,
    pub meta: serde_json::Value,
}

pub fn timestamp_now() -> String {
    time::OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}

pub fn ok<T: Serialize>(data: T) -> Json<Envelope<T>> {
    Json(Envelope {
        ok: true,
        timestamp: timestamp_now(),
        data: Some(data),
        error: None,
        meta: serde_json::json!({}),
    })
}
