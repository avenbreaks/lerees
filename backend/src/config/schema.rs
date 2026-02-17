use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub project: Project,
    pub services: Vec<Service>,
    pub logs: Vec<LogSource>,
    pub actions: Vec<Action>,
    pub env: EnvConfig,
    pub db: DbConfig,
    pub security: SecurityConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            project: Project::default(),
            services: Vec::new(),
            logs: Vec::new(),
            actions: Vec::new(),
            env: EnvConfig::default(),
            db: DbConfig::default(),
            security: SecurityConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Project {
    pub name: String,
    pub timezone: String,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            name: "my-app".to_string(),
            timezone: "Asia/Jakarta".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Service {
    pub name: String,
    pub url: String,
    pub health: Health,
}

impl Default for Service {
    fn default() -> Self {
        Self {
            name: String::new(),
            url: String::new(),
            health: Health::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Health {
    pub path: String,
    #[serde(rename = "intervalMs")]
    pub interval_ms: u64,
    #[serde(rename = "timeoutMs")]
    pub timeout_ms: u64,
}

impl Default for Health {
    fn default() -> Self {
        Self {
            path: "/health".to_string(),
            interval_ms: 5_000,
            timeout_ms: 1_500,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LogKind {
    File,
    Docker,
    Command,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LogSource {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: LogKind,
    pub path: Option<String>,
    pub container: Option<String>,
    pub command: Option<String>,
    #[serde(rename = "maxLines")]
    pub max_lines: usize,
    #[serde(rename = "rateLimitPerSec")]
    pub rate_limit_per_sec: usize,
    pub tail: Option<usize>,
    pub follow: bool,
}

impl Default for LogSource {
    fn default() -> Self {
        Self {
            name: String::new(),
            kind: LogKind::File,
            path: None,
            container: None,
            command: None,
            max_lines: 500,
            rate_limit_per_sec: 50,
            tail: None,
            follow: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Action {
    pub id: String,
    pub label: String,
    pub command: String,
    pub confirm: bool,
    #[serde(rename = "timeoutMs")]
    pub timeout_ms: u64,
}

impl Default for Action {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            command: String::new(),
            confirm: false,
            timeout_ms: 60_000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct EnvConfig {
    pub files: Vec<String>,
    #[serde(rename = "includeKeys")]
    pub include_keys: Vec<String>,
    #[serde(rename = "excludeKeys")]
    pub exclude_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DbConfig {
    pub enabled: bool,
    pub targets: Vec<DbTarget>,
}

impl Default for DbConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            targets: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DbTarget {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(rename = "urlEnvKey")]
    pub url_env_key: String,
    #[serde(rename = "timeoutMs")]
    pub timeout_ms: u64,
}

impl Default for DbTarget {
    fn default() -> Self {
        Self {
            name: String::new(),
            kind: String::new(),
            url_env_key: String::new(),
            timeout_ms: 1_500,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SecurityConfig {
    #[serde(rename = "commandAllowlist")]
    pub command_allowlist: Vec<String>,
    #[serde(rename = "envMaskPatterns")]
    pub env_mask_patterns: Vec<String>,
    #[serde(rename = "outputLimits")]
    pub output_limits: OutputLimits,
    #[serde(rename = "projectRoot")]
    pub project_root: Option<String>,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            command_allowlist: Vec::new(),
            env_mask_patterns: vec![
                ".*_SECRET.*".to_string(),
                ".*_TOKEN.*".to_string(),
                ".*_KEY.*".to_string(),
                "PASSWORD".to_string(),
            ],
            output_limits: OutputLimits::default(),
            project_root: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OutputLimits {
    #[serde(rename = "maxBytes")]
    pub max_bytes: usize,
    #[serde(rename = "maxLines")]
    pub max_lines: usize,
}

impl Default for OutputLimits {
    fn default() -> Self {
        Self {
            max_bytes: 200_000,
            max_lines: 2_000,
        }
    }
}
