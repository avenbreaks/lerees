use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use crate::{
    agents::{
        actions::{list_actions, run_action},
        db_ping::check_db_status,
        env_inspector::collect_masked_env,
        logs::list_sources,
        service_health::{refresh_service_statuses, snapshot_service_statuses, RefreshSource},
    },
    api::envelope::ok,
    config::{Config, LogKind},
    error::ApiResult,
    state::AppState,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/ping", get(ping))
        .route("/api/config", get(config_summary))
        .route("/api/services", get(services))
        .route("/api/services/status", get(services_status))
        .route(
            "/api/services/status/refresh",
            post(services_status_refresh),
        )
        .route("/api/logs/sources", get(log_sources))
        .route("/api/env", get(env_list))
        .route("/api/actions", get(actions_list))
        .route("/api/actions/{id}/run", post(action_run))
        .route("/api/db/status", get(db_status))
}

async fn ping() -> Json<crate::api::envelope::Envelope<serde_json::Value>> {
    ok(serde_json::json!({"pong": true}))
}

async fn config_summary(
    State(state): State<AppState>,
) -> Json<crate::api::envelope::Envelope<serde_json::Value>> {
    ok(sanitize_config(&state.cfg))
}

async fn services(
    State(state): State<AppState>,
) -> Json<crate::api::envelope::Envelope<serde_json::Value>> {
    let services = state
        .cfg
        .services
        .iter()
        .map(|service| {
            serde_json::json!({
                "name": service.name,
                "url": service.url,
                "health": {
                    "path": service.health.path,
                    "intervalMs": service.health.interval_ms,
                    "timeoutMs": service.health.timeout_ms,
                }
            })
        })
        .collect::<Vec<_>>();

    ok(serde_json::json!({"services": services}))
}

async fn services_status(
    State(state): State<AppState>,
) -> Json<crate::api::envelope::Envelope<serde_json::Value>> {
    let snapshot = snapshot_service_statuses(&state).await;
    ok(serde_json::json!({
        "services": snapshot.services,
        "meta": snapshot.meta,
    }))
}

async fn services_status_refresh(
    State(state): State<AppState>,
) -> Json<crate::api::envelope::Envelope<serde_json::Value>> {
    let _ = refresh_service_statuses(&state, RefreshSource::Manual).await;
    let snapshot = snapshot_service_statuses(&state).await;
    ok(serde_json::json!({
        "services": snapshot.services,
        "meta": snapshot.meta,
    }))
}

async fn log_sources(
    State(state): State<AppState>,
) -> Json<crate::api::envelope::Envelope<serde_json::Value>> {
    let sources = list_sources(&state.cfg);
    ok(serde_json::json!({ "sources": sources }))
}

async fn env_list(State(state): State<AppState>) -> ApiResult {
    let envs = collect_masked_env(&state.cfg)?;
    Ok(ok(serde_json::json!({ "env": envs })))
}

async fn actions_list(
    State(state): State<AppState>,
) -> Json<crate::api::envelope::Envelope<serde_json::Value>> {
    let actions = list_actions(&state.cfg);
    ok(serde_json::json!({ "actions": actions }))
}

#[derive(Debug, Deserialize)]
struct RunActionBody {
    confirmed: Option<bool>,
}

async fn action_run(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<RunActionBody>,
) -> ApiResult {
    let confirmed = body.confirmed.unwrap_or(false);
    let output = run_action(&state.cfg, &id, confirmed).await?;

    Ok(ok(serde_json::json!({
        "id": id,
        "exitCode": output.exit_code,
        "stdout": output.stdout,
        "stderr": output.stderr,
        "durationMs": output.duration_ms,
    })))
}

async fn db_status(
    State(state): State<AppState>,
) -> Json<crate::api::envelope::Envelope<serde_json::Value>> {
    let status = check_db_status(&state.cfg).await;
    ok(serde_json::json!(status))
}

fn sanitize_config(cfg: &Config) -> serde_json::Value {
    let logs = cfg
        .logs
        .iter()
        .map(|log| {
            serde_json::json!({
                "name": log.name,
                "type": match log.kind {
                    LogKind::File => "file",
                    LogKind::Docker => "docker",
                    LogKind::Command => "command",
                },
                "maxLines": log.max_lines,
                "rateLimitPerSec": log.rate_limit_per_sec,
            })
        })
        .collect::<Vec<_>>();

    let actions = list_actions(cfg);

    serde_json::json!({
        "project": {
            "name": cfg.project.name,
            "timezone": cfg.project.timezone,
        },
        "servicesCount": cfg.services.len(),
        "logs": logs,
        "actions": actions,
        "dbEnabled": cfg.db.enabled,
        "security": {
            "commandAllowlist": cfg.security.command_allowlist,
            "outputLimits": {
                "maxBytes": cfg.security.output_limits.max_bytes,
                "maxLines": cfg.security.output_limits.max_lines,
            },
        }
    })
}

#[cfg(test)]
mod tests {
    use axum::{
        body::{to_bytes, Body},
        http::{Request, StatusCode},
    };
    use serde_json::json;
    use tower::ServiceExt;

    use crate::{api::router, config::Config, state::AppState};

    #[tokio::test]
    async fn run_action_requires_confirmation() {
        let cfg = Config {
            actions: vec![crate::config::Action {
                id: "danger".to_string(),
                label: "Danger".to_string(),
                command: "echo should-not-run".to_string(),
                confirm: true,
                timeout_ms: 1000,
            }],
            security: crate::config::SecurityConfig {
                command_allowlist: vec!["echo".to_string()],
                ..Default::default()
            },
            ..Default::default()
        };

        let state = AppState::new(cfg).await.unwrap();
        let app = router(state);

        let req = Request::builder()
            .method("POST")
            .uri("/api/actions/danger/run")
            .header("content-type", "application/json")
            .body(Body::from(json!({"confirmed": false}).to_string()))
            .unwrap();

        let res = app.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);

        let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
        let payload: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(payload["ok"], false);
        assert_eq!(payload["error"]["code"], "E_ACTION_CONFIRM_REQUIRED");
    }
}
