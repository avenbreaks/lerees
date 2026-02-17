use std::time::Instant;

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

pub async fn refresh_service_statuses(state: &AppState) -> Vec<ServiceStatus> {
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

    statuses
}

pub async fn snapshot_service_statuses(state: &AppState) -> Vec<ServiceStatus> {
    let cache = state.service_cache.read().await;
    if cache.is_empty() {
        drop(cache);
        refresh_service_statuses(state).await
    } else {
        cache.values().cloned().collect()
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
        .timeout(std::time::Duration::from_millis(service.health.timeout_ms))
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
