use std::{collections::HashMap, sync::Arc};

use time::format_description::well_known::Rfc3339;
use tokio::sync::RwLock;

use crate::{
    agents::{logs::LogsHub, service_health::ServiceStatus},
    config::Config,
};

#[derive(Debug, Clone, Default)]
pub struct ServiceCacheMeta {
    pub last_refresh_at: Option<String>,
    pub last_refresh_unix_ms: Option<i128>,
    pub last_refresh_source: Option<String>,
    pub refresh_count: u64,
}

#[derive(Debug, Clone, Default)]
pub struct ServiceHealthSignal {
    pub error_streak: u64,
    pub last_error: Option<String>,
    pub last_ok_at: Option<String>,
}

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub http_client: reqwest::Client,
    pub service_cache: Arc<RwLock<HashMap<String, ServiceStatus>>>,
    pub service_meta: Arc<RwLock<ServiceCacheMeta>>,
    pub service_signals: Arc<RwLock<HashMap<String, ServiceHealthSignal>>>,
    pub logs_hub: Arc<LogsHub>,
}

impl AppState {
    pub async fn new(cfg: Config) -> anyhow::Result<Self> {
        let http_client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::limited(3))
            .build()?;

        let cfg = Arc::new(cfg);

        let state = Self {
            logs_hub: Arc::new(LogsHub::new(cfg.clone())),
            cfg,
            http_client,
            service_cache: Arc::new(RwLock::new(HashMap::new())),
            service_meta: Arc::new(RwLock::new(ServiceCacheMeta::default())),
            service_signals: Arc::new(RwLock::new(HashMap::new())),
        };

        crate::agents::service_health::start_background_pollers(state.clone());
        Ok(state)
    }

    pub fn service_stale_after_ms(&self) -> u64 {
        let min_interval = self
            .cfg
            .services
            .iter()
            .map(|service| service.health.interval_ms)
            .min()
            .unwrap_or(5_000);

        (min_interval.saturating_mul(2)).max(1_000)
    }

    pub async fn mark_service_refresh(&self, source: &str) {
        let now = time::OffsetDateTime::now_utc();
        let timestamp = now
            .format(&Rfc3339)
            .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string());
        let unix_ms = now.unix_timestamp_nanos() / 1_000_000;

        let mut meta = self.service_meta.write().await;
        meta.last_refresh_at = Some(timestamp);
        meta.last_refresh_unix_ms = Some(unix_ms);
        meta.last_refresh_source = Some(source.to_string());
        meta.refresh_count = meta.refresh_count.saturating_add(1);
    }

    pub async fn read_service_meta(&self) -> ServiceCacheMeta {
        self.service_meta.read().await.clone()
    }
}
