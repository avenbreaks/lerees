use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use futures::future::join_all;
use serde::Serialize;

use crate::{
    api::envelope::timestamp_now,
    config::Service,
    state::{AppState, ServiceHealthSignal},
};

const MAX_BACKOFF_MULTIPLIER: u64 = 8;
const MAX_POLL_DELAY_MS: u64 = 60_000;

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
    #[serde(rename = "serviceSignals")]
    pub service_signals: BTreeMap<String, ServiceSignalMeta>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServiceSignalMeta {
    #[serde(rename = "errorStreak")]
    pub error_streak: u64,
    #[serde(rename = "lastError")]
    pub last_error: Option<String>,
    #[serde(rename = "lastOkAt")]
    pub last_ok_at: Option<String>,
}

pub fn start_background_pollers(state: AppState) {
    for service in state.cfg.services.iter().cloned() {
        let state = state.clone();
        tokio::spawn(async move {
            loop {
                let status = check_one(state.http_client.clone(), service.clone()).await;
                let streak =
                    apply_partial_service_status(&state, status, RefreshSource::Background).await;

                let delay = compute_poll_delay_ms(
                    service.health.interval_ms.max(500),
                    streak,
                    &service.name,
                );
                tokio::time::sleep(Duration::from_millis(delay)).await;
            }
        });
    }
}

pub async fn refresh_service_statuses(
    state: &AppState,
    source: RefreshSource,
) -> Vec<ServiceStatus> {
    let checks = state
        .cfg
        .services
        .iter()
        .cloned()
        .map(|service| check_one(state.http_client.clone(), service))
        .collect::<Vec<_>>();

    let statuses = join_all(checks).await;

    {
        let mut cache = state.service_cache.write().await;
        cache.clear();
        for status in &statuses {
            cache.insert(status.name.clone(), status.clone());
        }
    }

    {
        let mut signals = state.service_signals.write().await;
        for status in &statuses {
            update_signal(&mut signals, status);
        }
    }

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

    let service_signals = {
        let signals = state.service_signals.read().await;
        signals
            .iter()
            .map(|(service, signal)| {
                (
                    service.clone(),
                    ServiceSignalMeta {
                        error_streak: signal.error_streak,
                        last_error: signal.last_error.clone(),
                        last_ok_at: signal.last_ok_at.clone(),
                    },
                )
            })
            .collect::<BTreeMap<_, _>>()
    };

    ServiceStatusSnapshot {
        services,
        meta: ServiceStatusSnapshotMeta {
            last_refresh_at: meta.last_refresh_at,
            last_refresh_source: meta.last_refresh_source,
            refresh_count: meta.refresh_count,
            stale_after_ms,
            stale,
            service_signals,
        },
    }
}

async fn apply_partial_service_status(
    state: &AppState,
    status: ServiceStatus,
    source: RefreshSource,
) -> u64 {
    {
        let mut cache = state.service_cache.write().await;
        cache.insert(status.name.clone(), status.clone());
    }

    let streak = {
        let mut signals = state.service_signals.write().await;
        update_signal(&mut signals, &status)
    };

    state.mark_service_refresh(source.as_str()).await;

    streak
}

fn update_signal(
    signals: &mut std::collections::HashMap<String, ServiceHealthSignal>,
    status: &ServiceStatus,
) -> u64 {
    let signal = signals
        .entry(status.name.clone())
        .or_insert_with(ServiceHealthSignal::default);

    if status.ok {
        signal.error_streak = 0;
        signal.last_error = None;
        signal.last_ok_at = Some(status.checked_at.clone());
    } else {
        signal.error_streak = signal.error_streak.saturating_add(1);
        signal.last_error = status.error.clone();
    }

    signal.error_streak
}

fn compute_poll_delay_ms(base_interval_ms: u64, error_streak: u64, service_name: &str) -> u64 {
    let backoff_multiplier = if error_streak == 0 {
        1
    } else {
        (1u64 << error_streak.min(3)).min(MAX_BACKOFF_MULTIPLIER)
    };

    let jitter_ceiling = (base_interval_ms / 5).max(50);
    let jitter_seed = service_name.bytes().fold(0u64, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(byte as u64)
    });
    let jitter_ms = jitter_seed % jitter_ceiling;

    base_interval_ms
        .saturating_mul(backoff_multiplier)
        .saturating_add(jitter_ms)
        .min(MAX_POLL_DELAY_MS)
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

#[cfg(test)]
mod tests {
    use super::compute_poll_delay_ms;

    #[test]
    fn poll_delay_increases_with_error_streak() {
        let base = 5_000;
        let delay_ok = compute_poll_delay_ms(base, 0, "api");
        let delay_err = compute_poll_delay_ms(base, 2, "api");

        assert!(delay_err > delay_ok);
    }

    #[test]
    fn poll_delay_is_capped() {
        let delay = compute_poll_delay_ms(30_000, 10, "api");
        assert!(delay <= 60_000);
    }
}
