pub mod envelope;
mod routes;
mod ws;

use axum::{http::Method, Router};
use tower_http::{
    cors::{AllowOrigin, Any, CorsLayer},
    trace::TraceLayer,
};

use crate::state::AppState;

pub fn router(state: AppState) -> Router {
    let allowed = AllowOrigin::list(vec![
        "http://127.0.0.1:3000".parse().expect("valid origin"),
        "http://localhost:3000".parse().expect("valid origin"),
    ]);

    let cors = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_origin(allowed)
        .allow_headers(Any);

    Router::new()
        .merge(routes::routes())
        .merge(ws::routes())
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}
