use std::{collections::HashMap, sync::Arc};

use tokio::sync::{broadcast, RwLock};

use crate::{agents::service_health::ServiceStatus, config::Config};

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub http_client: reqwest::Client,
    pub service_cache: Arc<RwLock<HashMap<String, ServiceStatus>>>,
    pub log_tx: broadcast::Sender<String>,
}

impl AppState {
    pub async fn new(cfg: Config) -> anyhow::Result<Self> {
        let http_client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::limited(3))
            .build()?;

        let (log_tx, _) = broadcast::channel(1024);

        Ok(Self {
            cfg: Arc::new(cfg),
            http_client,
            service_cache: Arc::new(RwLock::new(HashMap::new())),
            log_tx,
        })
    }
}
