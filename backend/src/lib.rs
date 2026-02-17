pub mod agents;
pub mod api;
pub mod cli;
pub mod config;
pub mod error;
pub mod security;
pub mod state;
pub mod templates;

use std::{net::SocketAddr, path::Path};

use anyhow::Context;
use tokio::net::TcpListener;
use tracing::info;

pub async fn serve(config_path: &Path, listen: SocketAddr) -> anyhow::Result<()> {
    let cfg = config::load_from_file(config_path)
        .with_context(|| format!("failed to load config from {}", config_path.display()))?;
    let state = state::AppState::new(cfg).await?;
    let app = api::router(state);

    let listener = TcpListener::bind(listen).await?;
    info!("lerees backend listening on http://{listen}");

    axum::serve(listener, app).await?;
    Ok(())
}
