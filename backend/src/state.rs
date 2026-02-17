use std::{collections::HashMap, sync::Arc};

use tokio::sync::RwLock;

use crate::{
    agents::{logs::LogsHub, service_health::ServiceStatus},
    config::Config,
};

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub http_client: reqwest::Client,
    pub service_cache: Arc<RwLock<HashMap<String, ServiceStatus>>>,
    pub logs_hub: Arc<LogsHub>,
}

impl AppState {
    pub async fn new(cfg: Config) -> anyhow::Result<Self> {
        let http_client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::limited(3))
            .build()?;

        let cfg = Arc::new(cfg);

        Ok(Self {
            logs_hub: Arc::new(LogsHub::new(cfg.clone())),
            cfg,
            http_client,
            service_cache: Arc::new(RwLock::new(HashMap::new())),
        })
    }
}
