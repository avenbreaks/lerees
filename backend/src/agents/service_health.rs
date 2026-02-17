use std::time::{Duration, Instant};

use futures::future::join_all;
use serde::Serialize;

use crate::{api::envelope::timestamp_now, config::Service, state::AppState};

#[derive(Debug, Clone, Serialize)]
pub struct ServiceStatus {
    pub name: String,
    pub url: String,
    pub health_url: String,
    pub ok: bool,
    pub status_code: Option<u16>,
    pub latency_ms: Option<u128>,
    pub error: Option<String>,
    pub checked_at: String,
}

#[derive(Debug, Clone, Copy)]
pub enum RefreshSource {
    OnDemand,
    Manual,
    Background,
}

impl RefreshSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OnDemand => "on_demand",
            Self::Manual => "manual",
            Self::Background => "background",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ServiceStatusSnapshot {
    pub services: Vec<ServiceStatus>,
    pub meta: ServiceStatusSnapshotMeta,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServiceStatusSnapshotMeta {
    #[serde(rename = "lastRefreshAt")]
    pub last_refresh_at: Option<String>,
    #[serde(rename = "lastRefreshSource")]
    pub last_refresh_source: Option<String>,
    #[serde(rename = "refreshCount")]
    pub refresh_count: u64,
    #[serde(rename = "staleAfterMs")]
    pub stale_after_ms: u64,
    pub stale: bool,
}

pub fn start_background_pollers(state: AppState) {
    for service in state.cfg.services.iter().cloned() {
        let state = state.clone();
        tokio::spawn(async move {
            loop {
                let status = check_one(state.http_client.clone(), service.clone()).await;
                {
                    let mut cache = state.service_cache.write().await;
                    cache.insert(status.name.clone(), status);
                }
                state.mark_service_refresh(RefreshSource::Background.as_str()).await;

                let interval = service.health.interval_ms.max(500);
                tokio::time::sleep(Duration::from_millis(interval)).await;
            }
        });
    }
}

pub async fn refresh_service_statuses(state: &AppState, source: RefreshSource) -> Vec<ServiceStatus> {
    let checks = state
        .cfg
        .services
        .iter()
        .cloned()
        .map(|service| check_one(state.http_client.clone(), service))
        .collect::<Vec<_>>();

    let statuses = join_all(checks).await;

    let mut cache = state.service_cache.write().await;
    cache.clear();
    for status in &statuses {
        cache.insert(status.name.clone(), status.clone());
    }
    drop(cache);

    state.mark_service_refresh(source.as_str()).await;

    statuses
}

pub async fn snapshot_service_statuses(state: &AppState) -> ServiceStatusSnapshot {
    let cache_empty = state.service_cache.read().await.is_empty();
    let meta_before_snapshot = state.read_service_meta().await;
    if cache_empty && meta_before_snapshot.refresh_count == 0 {
        let _ = refresh_service_statuses(state, RefreshSource::OnDemand).await;
    }

    let services = {
        let cache = state.service_cache.read().await;
        cache.values().cloned().collect::<Vec<_>>()
    };

    let meta = state.read_service_meta().await;
    let stale_after_ms = state.service_stale_after_ms();
    let now_unix_ms = time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000;

    let stale = match meta.last_refresh_unix_ms {
        Some(last) => now_unix_ms.saturating_sub(last) as u64 > stale_after_ms,
        None => true,
    };

    ServiceStatusSnapshot {
        services,
        meta: ServiceStatusSnapshotMeta {
            last_refresh_at: meta.last_refresh_at,
            last_refresh_source: meta.last_refresh_source,
            refresh_count: meta.refresh_count,
            stale_after_ms,
            stale,
        },
    }
}

async fn check_one(client: reqwest::Client, service: Service) -> ServiceStatus {
    let health_path = if service.health.path.starts_with('/') {
        service.health.path.clone()
    } else {
        format!("/{}", service.health.path)
    };
    let health_url = format!("{}{}", service.url.trim_end_matches('/'), health_path);

    let start = Instant::now();
    let result = client
        .get(&health_url)
        .timeout(Duration::from_millis(service.health.timeout_ms))
        .send()
        .await;

    match result {
        Ok(resp) => ServiceStatus {
            name: service.name,
            url: service.url,
            health_url,
            ok: resp.status().is_success(),
            status_code: Some(resp.status().as_u16()),
            latency_ms: Some(start.elapsed().as_millis()),
            error: None,
            checked_at: timestamp_now(),
        },
        Err(err) => ServiceStatus {
            name: service.name,
            url: service.url,
            health_url,
            ok: false,
            status_code: None,
            latency_ms: Some(start.elapsed().as_millis()),
            error: Some(err.to_string()),
            checked_at: timestamp_now(),
        },
    }
}
