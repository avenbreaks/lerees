use std::{
    process::Stdio,
    time::{Duration, Instant},
};

use tokio::process::Command;

use crate::{
    config::OutputLimits,
    error::AppError,
    security::mask::{collect_secret_values, Masker},
};

#[derive(Debug, Clone)]
pub struct CommandRunResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u128,
}

pub fn parse_command(cmd: &str) -> Result<(String, Vec<String>), AppError> {
    let parts = shell_words::split(cmd)
        .map_err(|e| AppError::bad_request("E_CMD_PARSE", format!("invalid command: {e}")))?;

    if parts.is_empty() {
        return Err(AppError::bad_request(
            "E_CMD_EMPTY",
            "command cannot be empty",
        ));
    }

    Ok((parts[0].clone(), parts[1..].to_vec()))
}

fn enforce_allowlist(bin: &str, allowlist: &[String]) -> Result<(), AppError> {
    if allowlist.iter().any(|entry| entry == bin) {
        Ok(())
    } else {
        Err(AppError::forbidden(
            "E_CMD_DENIED",
            format!("binary not allowed: {bin}"),
        ))
    }
}

fn limit_output(text: String, limits: &OutputLimits) -> String {
    let by_lines = text
        .lines()
        .take(limits.max_lines)
        .collect::<Vec<_>>()
        .join("\n");

    let mut bytes = by_lines.into_bytes();
    if bytes.len() > limits.max_bytes {
        bytes.truncate(limits.max_bytes);
    }

    String::from_utf8_lossy(&bytes).to_string()
}

pub async fn run_allowlisted(
    allowlist: &[String],
    env_mask_patterns: &[String],
    command: &str,
    timeout_ms: u64,
    output_limits: &OutputLimits,
) -> Result<CommandRunResult, AppError> {
    let (bin, args) = parse_command(command)?;
    enforce_allowlist(&bin, allowlist)?;

    let start = Instant::now();
    let child = Command::new(&bin)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| AppError::internal("E_CMD_SPAWN", format!("failed to spawn command: {e}")))?;

    let wait = tokio::time::timeout(Duration::from_millis(timeout_ms), child.wait_with_output())
        .await
        .map_err(|_| AppError::bad_request("E_CMD_TIMEOUT", "command execution timed out"))?
        .map_err(|e| {
            AppError::internal("E_CMD_WAIT", format!("failed while waiting command: {e}"))
        })?;

    let masker = Masker::from_patterns(env_mask_patterns)?;
    let secret_values = collect_secret_values(&masker);

    let stdout_raw = String::from_utf8_lossy(&wait.stdout).to_string();
    let stderr_raw = String::from_utf8_lossy(&wait.stderr).to_string();

    let stdout = limit_output(
        masker.redact_with_secret_values(&stdout_raw, &secret_values),
        output_limits,
    );
    let stderr = limit_output(
        masker.redact_with_secret_values(&stderr_raw, &secret_values),
        output_limits,
    );

    Ok(CommandRunResult {
        exit_code: wait.status.code().unwrap_or(-1),
        stdout,
        stderr,
        duration_ms: start.elapsed().as_millis(),
    })
}

#[cfg(test)]
mod tests {
    use super::{limit_output, parse_command, run_allowlisted};
    use crate::config::OutputLimits;

    #[test]
    fn parse_command_rejects_empty() {
        let err = parse_command("   ").unwrap_err();
        assert_eq!(err.code, "E_CMD_EMPTY");
    }

    #[test]
    fn parse_command_supports_quotes() {
        let (bin, args) = parse_command("echo 'hello world'").unwrap();
        assert_eq!(bin, "echo");
        assert_eq!(args, vec!["hello world"]);
    }

    #[test]
    fn output_limiter_applies_line_and_byte_caps() {
        let limits = OutputLimits {
            max_bytes: 8,
            max_lines: 2,
        };
        let output = limit_output("line1\nline2\nline3\n".to_string(), &limits);
        assert!(output.len() <= 8);
    }

    #[tokio::test]
    async fn run_allowlisted_denies_binary_outside_allowlist() {
        let err = run_allowlisted(
            &["echo".to_string()],
            &[],
            "ls -la",
            1000,
            &OutputLimits::default(),
        )
        .await
        .unwrap_err();

        assert_eq!(err.code, "E_CMD_DENIED");
    }
}
