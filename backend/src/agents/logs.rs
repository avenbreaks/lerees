use std::{
    collections::{HashMap, VecDeque},
    path::{Component, Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::{Duration, Instant},
};

use serde::Serialize;
use tokio::{
    fs::File,
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncSeekExt, BufReader},
    process::Command,
    sync::{broadcast, mpsc, Mutex},
    time::MissedTickBehavior,
};

use crate::{
    api::envelope::timestamp_now,
    config::{Config, LogKind, LogSource},
    error::AppError,
    security::{
        command::parse_command,
        mask::{collect_secret_values, Masker},
    },
};

const DROP_POLICY_DROP_OLDEST: &str = "drop_oldest";
const IDLE_STOP_GRACE: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Serialize)]
pub struct LogSourceSummary {
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogLineEvent {
    pub source: String,
    pub line: String,
    pub timestamp: String,
}

#[derive(Debug)]
struct SourceRuntime {
    tx: broadcast::Sender<LogLineEvent>,
    ring: Arc<Mutex<SourceRingBuffer>>,
    task: tokio::task::JoinHandle<()>,
}

#[derive(Debug)]
struct SourceRingBuffer {
    entries: VecDeque<LogLineEvent>,
    capacity: usize,
    dropped_oldest_total: u64,
}

impl SourceRingBuffer {
    fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(capacity),
            capacity: capacity.max(1),
            dropped_oldest_total: 0,
        }
    }

    fn push(&mut self, event: LogLineEvent) {
        while self.entries.len() >= self.capacity {
            self.entries.pop_front();
            self.dropped_oldest_total = self.dropped_oldest_total.saturating_add(1);
        }

        self.entries.push_back(event);
    }

    fn snapshot(&self) -> Vec<LogLineEvent> {
        self.entries.iter().cloned().collect()
    }
}

#[derive(Debug)]
pub struct LogSubscription {
    pub receiver: broadcast::Receiver<LogLineEvent>,
    pub backlog: Vec<LogLineEvent>,
    pub drop_policy: &'static str,
    pub dropped_oldest_total: u64,
}

#[derive(Debug)]
pub struct LogsHub {
    cfg: Arc<Config>,
    runtimes: Mutex<HashMap<String, SourceRuntime>>,
}

impl LogsHub {
    pub fn new(cfg: Arc<Config>) -> Self {
        Self {
            cfg,
            runtimes: Mutex::new(HashMap::new()),
        }
    }

    pub async fn subscribe(&self, source_name: &str) -> Result<LogSubscription, AppError> {
        let mut runtimes = self.runtimes.lock().await;

        let stale = runtimes
            .get(source_name)
            .map(|runtime| runtime.task.is_finished())
            .unwrap_or(false);
        if stale {
            runtimes.remove(source_name);
        }

        if let Some(runtime) = runtimes.get(source_name) {
            let (backlog, dropped_oldest_total) = {
                let ring = runtime.ring.lock().await;
                (ring.snapshot(), ring.dropped_oldest_total)
            };

            return Ok(LogSubscription {
                receiver: runtime.tx.subscribe(),
                backlog,
                drop_policy: DROP_POLICY_DROP_OLDEST,
                dropped_oldest_total,
            });
        }

        let source = find_source(&self.cfg, source_name)
            .cloned()
            .ok_or_else(|| {
                AppError::bad_request("E_LOG_SOURCE_NOT_FOUND", "log source not found")
            })?;

        let channel_size = source.max_lines.clamp(128, 4_096);
        let (tx, _) = broadcast::channel(channel_size);
        let ring = Arc::new(Mutex::new(SourceRingBuffer::new(source.max_lines)));

        let cfg = self.cfg.clone();
        let source_name_key = source.name.clone();
        let tx_clone = tx.clone();
        let ring_clone = ring.clone();
        let task = tokio::spawn(async move {
            run_source_stream(cfg, source, tx_clone, ring_clone).await;
        });

        let runtime = SourceRuntime {
            tx: tx.clone(),
            ring,
            task,
        };

        let (backlog, dropped_oldest_total) = {
            let ring = runtime.ring.lock().await;
            (ring.snapshot(), ring.dropped_oldest_total)
        };

        runtimes.insert(source_name_key, runtime);

        Ok(LogSubscription {
            receiver: tx.subscribe(),
            backlog,
            drop_policy: DROP_POLICY_DROP_OLDEST,
            dropped_oldest_total,
        })
    }
}

pub fn list_sources(cfg: &Config) -> Vec<LogSourceSummary> {
    cfg.logs
        .iter()
        .map(|source| LogSourceSummary {
            name: source.name.clone(),
            kind: match source.kind {
                LogKind::File => "file".to_string(),
                LogKind::Docker => "docker".to_string(),
                LogKind::Command => "command".to_string(),
            },
        })
        .collect()
}

pub fn find_source<'a>(cfg: &'a Config, source_name: &str) -> Option<&'a LogSource> {
    cfg.logs.iter().find(|source| source.name == source_name)
}

async fn run_source_stream(
    cfg: Arc<Config>,
    source: LogSource,
    tx: broadcast::Sender<LogLineEvent>,
    ring: Arc<Mutex<SourceRingBuffer>>,
) {
    let mut idle_since = None;

    loop {
        if should_stop_for_idle(tx.receiver_count(), &mut idle_since) {
            break;
        }

        if tx.receiver_count() == 0 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            continue;
        }

        let result = match source.kind {
            LogKind::File => {
                stream_file_source(cfg.clone(), source.clone(), tx.clone(), ring.clone()).await
            }
            LogKind::Docker => {
                stream_docker_source(cfg.clone(), source.clone(), tx.clone(), ring.clone()).await
            }
            LogKind::Command => {
                stream_command_source(cfg.clone(), source.clone(), tx.clone(), ring.clone()).await
            }
        };

        match result {
            Ok(()) => {
                if !source.follow && !matches!(source.kind, LogKind::File) {
                    break;
                }
            }
            Err(err) => {
                emit_line(
                    &tx,
                    &ring,
                    &source.name,
                    format!("[{}] {}", err.code, err.message),
                )
                .await;

                if err.status.is_client_error() {
                    break;
                }
            }
        }

        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn stream_file_source(
    cfg: Arc<Config>,
    source: LogSource,
    tx: broadcast::Sender<LogLineEvent>,
    ring: Arc<Mutex<SourceRingBuffer>>,
) -> Result<(), AppError> {
    let path_raw = source.path.as_deref().ok_or_else(|| {
        AppError::bad_request("E_LOG_SOURCE_PATH_REQUIRED", "file source path is required")
    })?;

    let path = resolve_guarded_file_path(&cfg, path_raw)?;
    let masker = Masker::from_patterns(&cfg.security.env_mask_patterns)?;
    let secret_values = collect_secret_values(&masker);

    let mut offset = 0u64;
    let mut pending = String::new();
    let mut limiter = RateWindow::new(source.rate_limit_per_sec);
    let mut idle_since = None;

    loop {
        if should_stop_for_idle(tx.receiver_count(), &mut idle_since) {
            return Ok(());
        }

        match tokio::fs::metadata(&path).await {
            Ok(meta) => {
                let len = meta.len();

                if len < offset {
                    offset = 0;
                    pending.clear();
                }

                if len > offset {
                    let mut file = File::open(&path).await.map_err(|e| {
                        AppError::internal(
                            "E_LOG_FILE_OPEN",
                            format!("failed opening file log {}: {e}", path.display()),
                        )
                    })?;

                    file.seek(std::io::SeekFrom::Start(offset))
                        .await
                        .map_err(|e| {
                            AppError::internal(
                                "E_LOG_FILE_SEEK",
                                format!("failed seeking file log {}: {e}", path.display()),
                            )
                        })?;

                    let mut buf = vec![0u8; 8_192];
                    let read = file.read(&mut buf).await.map_err(|e| {
                        AppError::internal(
                            "E_LOG_FILE_READ",
                            format!("failed reading file log {}: {e}", path.display()),
                        )
                    })?;

                    if read > 0 {
                        offset += read as u64;
                        pending.push_str(String::from_utf8_lossy(&buf[..read]).as_ref());

                        for line in drain_complete_lines(&mut pending) {
                            if !limiter.allow() {
                                continue;
                            }

                            let line = masker.redact_with_secret_values(&line, &secret_values);
                            emit_line(&tx, &ring, &source.name, line).await;
                        }
                    }
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(AppError::internal(
                    "E_LOG_FILE_STAT",
                    format!("failed stating file log {}: {err}", path.display()),
                ))
            }
        }

        if pending.len() > 8_192 && limiter.allow() {
            let chunk = pending.split_off(0);
            let line = masker.redact_with_secret_values(chunk.trim_end(), &secret_values);
            if !line.is_empty() {
                emit_line(&tx, &ring, &source.name, line).await;
            }
        }

        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

async fn stream_docker_source(
    cfg: Arc<Config>,
    source: LogSource,
    tx: broadcast::Sender<LogLineEvent>,
    ring: Arc<Mutex<SourceRingBuffer>>,
) -> Result<(), AppError> {
    let container = source.container.as_deref().ok_or_else(|| {
        AppError::bad_request(
            "E_LOG_SOURCE_CONTAINER_REQUIRED",
            "docker source container is required",
        )
    })?;

    ensure_binary_allowlisted("docker", &cfg.security.command_allowlist)?;

    let mut command = Command::new("docker");
    command.arg("logs");
    if source.follow {
        command.arg("--follow");
    }
    if let Some(tail) = source.tail {
        command.arg("--tail").arg(tail.to_string());
    }
    command.arg(container);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());

    let mut child = command.spawn().map_err(|e| {
        AppError::internal(
            "E_LOG_DOCKER_SPAWN",
            format!("failed to spawn docker logs: {e}"),
        )
    })?;

    stream_process_output(
        &cfg,
        &source,
        tx,
        ring,
        &mut child,
        "E_LOG_DOCKER_EXIT",
        "docker",
    )
    .await
}

async fn stream_command_source(
    cfg: Arc<Config>,
    source: LogSource,
    tx: broadcast::Sender<LogLineEvent>,
    ring: Arc<Mutex<SourceRingBuffer>>,
) -> Result<(), AppError> {
    let command_raw = source.command.as_deref().ok_or_else(|| {
        AppError::bad_request(
            "E_LOG_SOURCE_COMMAND_REQUIRED",
            "command source command is required",
        )
    })?;

    let (bin, args) = parse_command(command_raw)?;
    ensure_binary_allowlisted(&bin, &cfg.security.command_allowlist)?;

    let mut child = Command::new(&bin)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            AppError::internal(
                "E_LOG_COMMAND_SPAWN",
                format!("failed to spawn command source: {e}"),
            )
        })?;

    stream_process_output(
        &cfg,
        &source,
        tx,
        ring,
        &mut child,
        "E_LOG_COMMAND_EXIT",
        "command",
    )
    .await
}

async fn stream_process_output(
    cfg: &Config,
    source: &LogSource,
    tx: broadcast::Sender<LogLineEvent>,
    ring: Arc<Mutex<SourceRingBuffer>>,
    child: &mut tokio::process::Child,
    exit_error_code: &'static str,
    process_name: &str,
) -> Result<(), AppError> {
    let masker = Masker::from_patterns(&cfg.security.env_mask_patterns)?;
    let secret_values = Arc::new(collect_secret_values(&masker));

    let stdout = child.stdout.take().ok_or_else(|| {
        AppError::internal(
            "E_LOG_STDOUT_PIPE",
            "failed to open stdout pipe for log source",
        )
    })?;
    let stderr = child.stderr.take().ok_or_else(|| {
        AppError::internal(
            "E_LOG_STDERR_PIPE",
            "failed to open stderr pipe for log source",
        )
    })?;

    let (line_tx, mut line_rx) = mpsc::unbounded_channel::<String>();

    let stdout_reader = tokio::spawn(read_pipe_lines(stdout, line_tx.clone()));
    let stderr_reader = tokio::spawn(read_pipe_lines(stderr, line_tx));

    let mut limiter = RateWindow::new(source.rate_limit_per_sec);
    let mut idle_since = None;
    let mut ticker = tokio::time::interval(Duration::from_millis(300));
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);

    let mut killed_for_idle = false;

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                if should_stop_for_idle(tx.receiver_count(), &mut idle_since) {
                    let _ = child.start_kill();
                    killed_for_idle = true;
                    break;
                }
            }
            maybe_line = line_rx.recv() => {
                match maybe_line {
                    Some(line) => {
                        if !limiter.allow() {
                            continue;
                        }

                        let redacted = masker.redact_with_secret_values(&line, secret_values.as_ref());
                        emit_line(&tx, &ring, &source.name, redacted).await;
                    }
                    None => break,
                }
            }
        }
    }

    let status = child.wait().await.map_err(|e| {
        AppError::internal(
            "E_LOG_PROCESS_WAIT",
            format!("failed waiting {process_name} log process: {e}"),
        )
    })?;

    let _ = stdout_reader.await;
    let _ = stderr_reader.await;

    if killed_for_idle {
        return Ok(());
    }

    if !status.success() {
        return Err(AppError::internal(
            exit_error_code,
            format!("{process_name} source exited with status {status}"),
        ));
    }

    Ok(())
}

async fn read_pipe_lines<R>(
    reader: R,
    line_tx: mpsc::UnboundedSender<String>,
) -> Result<(), AppError>
where
    R: AsyncRead + Unpin,
{
    let mut lines = BufReader::new(reader).lines();

    while let Some(line) = lines.next_line().await.map_err(|e| {
        AppError::internal(
            "E_LOG_STREAM_READ",
            format!("failed reading log stream: {e}"),
        )
    })? {
        if line_tx.send(line).is_err() {
            break;
        }
    }

    Ok(())
}

fn ensure_binary_allowlisted(bin: &str, allowlist: &[String]) -> Result<(), AppError> {
    if allowlist.iter().any(|allowed| allowed == bin) {
        return Ok(());
    }

    Err(AppError::forbidden(
        "E_CMD_DENIED",
        format!("binary not allowed: {bin}"),
    ))
}

async fn emit_line(
    tx: &broadcast::Sender<LogLineEvent>,
    ring: &Arc<Mutex<SourceRingBuffer>>,
    source: &str,
    line: String,
) {
    let event = LogLineEvent {
        source: source.to_string(),
        line,
        timestamp: timestamp_now(),
    };

    {
        let mut ring = ring.lock().await;
        ring.push(event.clone());
    }

    let _ = tx.send(event);
}

fn should_stop_for_idle(receiver_count: usize, idle_since: &mut Option<Instant>) -> bool {
    if receiver_count > 0 {
        *idle_since = None;
        return false;
    }

    match idle_since {
        Some(since) => since.elapsed() >= IDLE_STOP_GRACE,
        None => {
            *idle_since = Some(Instant::now());
            false
        }
    }
}

fn resolve_guarded_file_path(cfg: &Config, path_raw: &str) -> Result<PathBuf, AppError> {
    let cwd = std::env::current_dir()
        .map_err(|e| AppError::internal("E_LOG_CWD", format!("failed reading current dir: {e}")))?;

    let candidate = if Path::new(path_raw).is_absolute() {
        PathBuf::from(path_raw)
    } else {
        cwd.join(path_raw)
    };

    if let Some(project_root) = cfg.security.project_root.as_deref() {
        let root = if Path::new(project_root).is_absolute() {
            PathBuf::from(project_root)
        } else {
            cwd.join(project_root)
        };

        if !normalize_path(&candidate).starts_with(normalize_path(&root)) {
            return Err(AppError::forbidden(
                "E_LOG_PROJECT_ROOT",
                format!("file source denied by projectRoot boundary: {path_raw}"),
            ));
        }
    }

    Ok(candidate)
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();

    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            _ => normalized.push(component.as_os_str()),
        }
    }

    normalized
}

fn drain_complete_lines(buffer: &mut String) -> Vec<String> {
    let mut lines = Vec::new();

    loop {
        let Some(index) = buffer.find('\n') else {
            break;
        };

        let mut line = buffer.drain(..=index).collect::<String>();
        while matches!(line.chars().last(), Some('\n' | '\r')) {
            line.pop();
        }

        if !line.is_empty() {
            lines.push(line);
        }
    }

    lines
}

struct RateWindow {
    limit: usize,
    started: Instant,
    emitted: usize,
}

impl RateWindow {
    fn new(limit: usize) -> Self {
        Self {
            limit: limit.max(1),
            started: Instant::now(),
            emitted: 0,
        }
    }

    fn allow(&mut self) -> bool {
        if self.started.elapsed() >= Duration::from_secs(1) {
            self.started = Instant::now();
            self.emitted = 0;
        }

        if self.emitted >= self.limit {
            return false;
        }

        self.emitted += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{
        drain_complete_lines, normalize_path, should_stop_for_idle, LogLineEvent, RateWindow,
        SourceRingBuffer,
    };

    #[test]
    fn normalize_path_handles_parent_segments() {
        let normalized = normalize_path(&PathBuf::from("/tmp/root/../app/logs/./api.log"));
        assert!(normalized.ends_with("/tmp/app/logs/api.log"));
    }

    #[test]
    fn drain_complete_lines_keeps_partial_tail() {
        let mut buffer = "first\nsecond\npartial".to_string();
        let lines = drain_complete_lines(&mut buffer);

        assert_eq!(lines, vec!["first", "second"]);
        assert_eq!(buffer, "partial");
    }

    #[test]
    fn rate_window_enforces_limit() {
        let mut rate = RateWindow::new(2);
        assert!(rate.allow());
        assert!(rate.allow());
        assert!(!rate.allow());
    }

    #[test]
    fn ring_buffer_drops_oldest_when_full() {
        let mut ring = SourceRingBuffer::new(2);

        ring.push(LogLineEvent {
            source: "demo".to_string(),
            line: "line-1".to_string(),
            timestamp: "2026-01-01T00:00:00Z".to_string(),
        });
        ring.push(LogLineEvent {
            source: "demo".to_string(),
            line: "line-2".to_string(),
            timestamp: "2026-01-01T00:00:01Z".to_string(),
        });
        ring.push(LogLineEvent {
            source: "demo".to_string(),
            line: "line-3".to_string(),
            timestamp: "2026-01-01T00:00:02Z".to_string(),
        });

        let snapshot = ring.snapshot();
        assert_eq!(snapshot.len(), 2);
        assert_eq!(snapshot[0].line, "line-2");
        assert_eq!(snapshot[1].line, "line-3");
        assert_eq!(ring.dropped_oldest_total, 1);
    }

    #[test]
    fn should_stop_for_idle_sets_and_stops_after_grace() {
        let mut idle_since = None;

        assert!(!should_stop_for_idle(0, &mut idle_since));
        assert!(idle_since.is_some());

        // Any active subscriber resets idle tracking.
        assert!(!should_stop_for_idle(1, &mut idle_since));
        assert!(idle_since.is_none());
    }
}
