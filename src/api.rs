//! HTTP API handlers: `/health`, `/api/detect`, `/api/stats` (Chinho v2.0).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::Semaphore;

use crate::config::AppConfig;
use crate::inference::ChinhoEngine;

#[derive(Clone)]
pub struct AppState {
    pub engine: Arc<ChinhoEngine>,
    pub cfg: Arc<AppConfig>,
    pub semaphore: Arc<Semaphore>,
    pub started_at: Instant,
    pub total_requests: Arc<AtomicU64>,
    pub total_ai: Arc<AtomicU64>,
    pub total_human: Arc<AtomicU64>,
    pub total_errors: Arc<AtomicU64>,
    pub sum_latency_us: Arc<AtomicU64>,
}

#[derive(Debug, Deserialize)]
pub struct DetectRequest {
    pub text: String,
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ScriptBreakdown {
    pub bengali: f64,
    pub latin: f64,
    pub digit: f64,
}

#[derive(Debug, Serialize)]
pub struct SignalReadout {
    pub burstiness_cv: f64,
    pub lexical_diversity: f64,
    pub punctuation_ratio: f64,
    pub sentence_count: usize,
    pub char_count: usize,
    pub token_count: usize,
    pub truncated: bool,
}

#[derive(Debug, Serialize)]
pub struct DetectResponse {
    pub model_used: &'static str,
    pub model_label: &'static str,
    pub probability: f64,
    pub label: &'static str,
    pub word_count: usize,
    pub confidence_tier: &'static str,
    pub threshold: f64,
    pub threshold_used: f64,
    pub warning: Option<&'static str>,
    pub script_breakdown: ScriptBreakdown,
    pub signals: SignalReadout,
    pub latency_ms: f64,
}

pub async fn health_handler(State(state): State<AppState>) -> impl IntoResponse {
    Json(json!({
        "status": "ok",
        "service": "chinho",
        "version": env!("CARGO_PKG_VERSION"),
        "default_model": "v4",
        "models_loaded": ["v4", "v3", "v2"],
        "uptime_secs": state.started_at.elapsed().as_secs(),
        "model_loaded": true,
        "v4_size_mb": round2((state.engine.v4.model_size_bytes as f64) / (1024.0 * 1024.0)),
        "v3_flash_size_mb": round2((state.engine.v3_flash.model_size_bytes as f64) / (1024.0 * 1024.0)),
        "v2_size_mb": round2((state.engine.v2.model_size_bytes as f64) / (1024.0 * 1024.0)),
        "features_version": state.engine.v3_flash.scaler.version,
        "threshold": state.engine.threshold,
        "available_slots": state.semaphore.available_permits(),
    }))
}

pub async fn stats_handler(State(state): State<AppState>) -> impl IntoResponse {
    let total = state.total_requests.load(Ordering::Relaxed);
    let avg_latency_ms = if total > 0 {
        (state.sum_latency_us.load(Ordering::Relaxed) as f64) / (total as f64) / 1000.0
    } else {
        0.0
    };

    Json(json!({
        "service": "chinho",
        "version": env!("CARGO_PKG_VERSION"),
        "uptime_secs": state.started_at.elapsed().as_secs(),
        "model": {
            "default": "v3-flash",
            "v3_flash": {
                "name": state.engine.v3_flash.label,
                "size_mb": round2((state.engine.v3_flash.model_size_bytes as f64) / (1024.0 * 1024.0)),
                "vocab_size": state.engine.v3_flash.vocab_size,
            },
            "v2": {
                "name": state.engine.v2.label,
                "size_mb": round2((state.engine.v2.model_size_bytes as f64) / (1024.0 * 1024.0)),
                "vocab_size": state.engine.v2.vocab_size,
            },
            "quantization": "INT8 Dynamic",
            "tokenizer": "SentencePiece BPE (16k)",
            "max_seq_len": state.engine.max_seq_len,
            "threshold": state.engine.threshold,
            "style_features": crate::features::NUM_FEATURES,
            "scaler_version": state.engine.v2.scaler.version,
            "scaler_clip": state.engine.v2.scaler.clip,
            "scaler_n_fit": state.engine.v2.scaler.n_samples_fit,
        },
        "runtime": {
            "total_requests": total,
            "total_ai_predictions": state.total_ai.load(Ordering::Relaxed),
            "total_human_predictions": state.total_human.load(Ordering::Relaxed),
            "total_errors": state.total_errors.load(Ordering::Relaxed),
            "avg_latency_ms": round2(avg_latency_ms),
            "max_concurrency": state.cfg.max_concurrency,
            "min_recommended_words": state.cfg.min_recommended_words,
        },
    }))
}

pub async fn detect_handler(
    State(state): State<AppState>,
    Json(payload): Json<DetectRequest>,
) -> Response {
    let text = payload.text.trim().to_string();

    if text.is_empty() {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "empty_text",
                "message": "অনুগ্রহ করে কিছু বাংলা বা Banglish লেখা দিন।"
            })),
        )
            .into_response();
    }

    if text.len() > state.cfg.max_text_bytes {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({
                "error": "text_too_large",
                "message": format!("লেখাটি খুব বড় (সর্বোচ্চ {} বাইট)।", state.cfg.max_text_bytes)
            })),
        )
            .into_response();
    }

    let permit = match state.semaphore.clone().try_acquire_owned() {
        Ok(p) => p,
        Err(_) => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({
                    "error": "server_busy",
                    "message": "সার্ভার এখন ব্যস্ত। অনুগ্রহ করে একটু পর আবার চেষ্টা করুন।"
                })),
            )
                .into_response();
        }
    };

    let model_choice = payload.model.clone();
    let engine = state.engine.clone();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        engine.predict(&text, model_choice.as_deref())
    })
    .await;

    match result {
        Ok(Ok(out)) => {
            state.total_requests.fetch_add(1, Ordering::Relaxed);
            state
                .sum_latency_us
                .fetch_add((out.latency_ms * 1000.0) as u64, Ordering::Relaxed);
            if out.label == "AI" {
                state.total_ai.fetch_add(1, Ordering::Relaxed);
            } else {
                state.total_human.fetch_add(1, Ordering::Relaxed);
            }

            let warning = if out.word_count < state.cfg.min_recommended_words {
                Some("সঠিক বিশ্লেষণের জন্য অন্তত ৮০–১০০ শব্দের বাংলা লেখা দিন।")
            } else {
                None
            };

            let resp = DetectResponse {
                model_used: out.model_used,
                model_label: out.model_label,
                probability: round4(out.probability),
                label: out.label,
                word_count: out.word_count,
                confidence_tier: out.confidence_tier,
                threshold: out.threshold_used,
                threshold_used: out.threshold_used,
                warning,
                script_breakdown: ScriptBreakdown {
                    bengali: round4(out.bengali_char_ratio),
                    latin: round4(out.latin_char_ratio),
                    digit: round4(out.digit_ratio),
                },
                signals: SignalReadout {
                    burstiness_cv: round4(out.burstiness_cv),
                    lexical_diversity: round4(out.type_token_ratio),
                    punctuation_ratio: round4(out.punctuation_ratio),
                    sentence_count: out.sentence_count,
                    char_count: out.char_count,
                    token_count: out.token_count,
                    truncated: out.token_count >= state.engine.max_seq_len,
                },
                latency_ms: round2(out.latency_ms),
            };

            (StatusCode::OK, Json(resp)).into_response()
        }
        Ok(Err(crate::inference::InferenceError::UnknownModel(m))) => (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": "unknown_model",
                "message": format!("Unknown model '{m}'. Use 'v3-flash' or 'v2'.")
            })),
        )
            .into_response(),
        Ok(Err(e)) => {
            state.total_errors.fetch_add(1, Ordering::Relaxed);
            tracing::error!("inference error: {e}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "error": "inference_failed",
                    "message": "বিশ্লেষণ করতে সমস্যা হয়েছে। অনুগ্রহ করে আবার চেষ্টা করুন।"
                })),
            )
                .into_response()
        }
        Err(e) => {
            state.total_errors.fetch_add(1, Ordering::Relaxed);
            tracing::error!("blocking task join error: {e}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "error": "task_failed",
                    "message": "অভ্যন্তরীণ সার্ভার ত্রুটি।"
                })),
            )
                .into_response()
        }
    }
}

#[inline]
fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

#[inline]
fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
