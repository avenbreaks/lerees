use serde::Serialize;

use crate::{
    config::{Action, Config},
    error::AppError,
    security::command::{run_allowlisted, CommandRunResult},
};

#[derive(Debug, Clone, Serialize)]
pub struct ActionSummary {
    pub id: String,
    pub label: String,
    pub confirm: bool,
    #[serde(rename = "timeoutMs")]
    pub timeout_ms: u64,
}

pub fn list_actions(cfg: &Config) -> Vec<ActionSummary> {
    cfg.actions
        .iter()
        .map(|action| ActionSummary {
            id: action.id.clone(),
            label: action.label.clone(),
            confirm: action.confirm,
            timeout_ms: action.timeout_ms,
        })
        .collect()
}

pub fn find_action<'a>(cfg: &'a Config, id: &str) -> Option<&'a Action> {
    cfg.actions.iter().find(|action| action.id == id)
}

pub async fn run_action(
    cfg: &Config,
    action_id: &str,
    confirmed: bool,
) -> Result<CommandRunResult, AppError> {
    let action = find_action(cfg, action_id)
        .ok_or_else(|| AppError::bad_request("E_ACTION_NOT_FOUND", "action not found"))?;

    if action.confirm && !confirmed {
        return Err(AppError::bad_request(
            "E_ACTION_CONFIRM_REQUIRED",
            "action requires confirmed=true",
        ));
    }

    run_allowlisted(
        &cfg.security.command_allowlist,
        &cfg.security.env_mask_patterns,
        &action.command,
        action.timeout_ms,
        &cfg.security.output_limits,
    )
    .await
}
