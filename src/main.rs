//! Chinho (চিহ্ন) v2.0 — Fast, lightweight Bengali AI vs. Human Text Detector server.

mod api;
mod config;
mod downloads;
mod features;
mod inference;
mod middleware;
mod tokenizer;

use std::net::SocketAddr;
use std::sync::atomic::AtomicU64;
use std::sync::Arc;
use std::time::Instant;

use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderValue, Method};
use axum::middleware as axum_mw;
use axum::routing::{get, post};
use axum::Router;
use tokio::sync::Semaphore;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::api::AppState;
use crate::config::AppConfig;
use crate::inference::ChinhoEngine;
use crate::middleware::{rate_limit_middleware, security_headers_middleware, RateLimiter};

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "chinho=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let cfg = Arc::new(AppConfig::from_env());
    tracing::info!(
        "Starting Chinho v{} on {}:{} (threshold={:.2}, max_concurrency={}, ort_threads={})",
        env!("CARGO_PKG_VERSION"),
        cfg.host,
        cfg.port,
        cfg.decision_threshold,
        cfg.max_concurrency,
        cfg.ort_intra_threads
    );

    let load_start = Instant::now();
    let engine = match ChinhoEngine::load(&cfg) {
        Ok(e) => Arc::new(e),
        Err(err) => {
            tracing::error!("Fatal: failed to load Chinho v2 engine: {err}");
            std::process::exit(1);
        }
    };
    tracing::info!(
        "Models loaded in {:.1} ms | v4={:.2} MB | v3={:.2} MB | v2={:.2} MB | vocab={} | features=v{} ({}) | max_seq={}",
        load_start.elapsed().as_secs_f64() * 1000.0,
        (engine.v4.model_size_bytes as f64) / (1024.0 * 1024.0),
        (engine.v3_flash.model_size_bytes as f64) / (1024.0 * 1024.0),
        (engine.v2.model_size_bytes as f64) / (1024.0 * 1024.0),
        engine.v4.vocab_size,
        engine.v4.scaler.version,
        crate::features::NUM_FEATURES,
        engine.max_seq_len
    );

    let state = AppState {
        engine,
        cfg: cfg.clone(),
        semaphore: Arc::new(Semaphore::new(cfg.max_concurrency)),
        started_at: Instant::now(),
        total_requests: Arc::new(AtomicU64::new(0)),
        total_ai: Arc::new(AtomicU64::new(0)),
        total_human: Arc::new(AtomicU64::new(0)),
        total_errors: Arc::new(AtomicU64::new(0)),
        sum_latency_us: Arc::new(AtomicU64::new(0)),
    };

    let limiter = RateLimiter::new(cfg.rate_limit_max, cfg.rate_limit_window_secs);
    let cors = build_cors(&cfg.cors_origins);
    let dl_dir = cfg
        .model_path
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("models"));
    let dl_state = downloads::DownloadState::build(&dl_dir);

    let detect_route = Router::new()
        .route("/api/detect", post(api::detect_handler))
        .layer(axum_mw::from_fn_with_state(limiter, rate_limit_middleware));

    let download_routes = Router::new()
        .route("/api/model-info", get(downloads::model_info_handler))
        .route(
            "/download/bundle-v4",
            get(downloads::download_v4_bundle_handler),
        )
        .route("/download/bundle", get(downloads::download_bundle_handler))
        .route(
            "/download/bundle-v3",
            get(downloads::download_v3_bundle_handler),
        )
        .route(
            "/download/{artifact}",
            get(downloads::download_artifact_handler),
        )
        .with_state(dl_state);

    let app = Router::new()
        .route("/health", get(api::health_handler))
        .route("/api/stats", get(api::stats_handler))
        .route_service("/", ServeFile::new(cfg.static_dir.join("index.html")))
        .route_service("/detect", ServeFile::new(cfg.static_dir.join("detect.html")))
        .route_service("/benchmarks", ServeFile::new(cfg.static_dir.join("benchmarks.html")))
        .route_service("/models", ServeFile::new(cfg.static_dir.join("models.html")))
        .route_service("/api", ServeFile::new(cfg.static_dir.join("api.html")))
        .route_service("/about", ServeFile::new(cfg.static_dir.join("about.html")))
        .route_service("/data/benchmarks.json", ServeFile::new("data/benchmarks.json"))
        .merge(detect_route)
        .merge(download_routes)
        .fallback_service(ServeDir::new(&cfg.static_dir).append_index_html_on_directories(true))
        .layer(DefaultBodyLimit::max(cfg.max_body_bytes))
        .layer(CompressionLayer::new())
        .layer(cors)
        .layer(axum_mw::from_fn(security_headers_middleware))
        .with_state(state);

    let addr: SocketAddr = format!("{}:{}", cfg.host, cfg.port)
        .parse()
        .unwrap_or_else(|_| SocketAddr::from(([0, 0, 0, 0], cfg.port)));

    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(err) => {
            tracing::error!("Failed to bind {addr}: {err}");
            std::process::exit(1);
        }
    };

    tracing::info!("Chinho v2.0 listening on http://{addr}");
    if let Err(err) = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    {
        tracing::error!("Server error: {err}");
        std::process::exit(1);
    }
    tracing::info!("Chinho shut down cleanly.");
}

fn build_cors(origins: &str) -> CorsLayer {
    let base = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers(Any);
    if origins.trim() == "*" {
        return base.allow_origin(Any);
    }
    let list: Vec<HeaderValue> = origins
        .split(',')
        .map(str::trim)
        .filter_map(|s| HeaderValue::from_str(s).ok())
        .collect();
    if list.is_empty() {
        base.allow_origin(Any)
    } else {
        base.allow_origin(list)
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("Shutdown signal received, draining in-flight requests...");
}
