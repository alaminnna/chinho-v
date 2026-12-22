//! Central runtime configuration loaded from environment variables (Chinho v2.0).

use std::env;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub v4_model_path: PathBuf,
    pub v4_scaler_path: PathBuf,
    pub v4_tokenizer_path: PathBuf,
    pub model_path: PathBuf,
    pub v3_model_path: PathBuf,
    pub v3_scaler_path: PathBuf,
    pub v3_tokenizer_path: PathBuf,
    pub tokenizer_path: PathBuf,
    pub scaler_path: PathBuf,
    pub static_dir: PathBuf,
    /// Maximum text payload length in bytes (UTF-8).
    pub max_text_bytes: usize,
    /// Maximum HTTP request body size in bytes.
    pub max_body_bytes: usize,
    /// Maximum sequence length passed to the tokenizer/ONNX model.
    pub max_seq_len: usize,
    /// Word count below which a short-text variance warning is returned.
    pub min_recommended_words: usize,
    /// Maximum concurrent ONNX inference calls (guards 512 MB RAM budget).
    pub max_concurrency: usize,
    /// ONNX Runtime intra-op thread count (0 = auto / all cores).
    pub ort_intra_threads: usize,
    /// Rate limit: max requests per IP per window.
    pub rate_limit_max: usize,
    /// Rate limit window length in seconds.
    pub rate_limit_window_secs: u64,
    /// Decision threshold for AI probability (v2 default: 0.60).
    pub decision_threshold: f64,
    /// Optional comma-separated allowed CORS origins (default: "*").
    pub cors_origins: String,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let models_dir = PathBuf::from(env_str("CHINHO_MODELS_DIR", "models"));
        Self {
            host: env_str("HOST", "0.0.0.0"),
            port: env_parse("PORT", 8080),
            v4_model_path: PathBuf::from(env_str(
                "CHINHO_V4_MODEL_PATH",
                &models_dir.join("v4").join("model_int8.onnx").to_string_lossy(),
            )),
            v4_scaler_path: PathBuf::from(env_str(
                "CHINHO_V4_SCALER_PATH",
                &models_dir.join("v4").join("scaler.json").to_string_lossy(),
            )),
            v4_tokenizer_path: PathBuf::from(env_str(
                "CHINHO_V4_TOKENIZER_PATH",
                &models_dir.join("v4").join("tokenizer.model").to_string_lossy(),
            )),
            model_path: PathBuf::from(env_str(
                "CHINHO_MODEL_PATH",
                &models_dir.join("model_int8.onnx").to_string_lossy(),
            )),
            v3_model_path: PathBuf::from(env_str(
                "CHINHO_V3_MODEL_PATH",
                &models_dir
                    .join("chinho_v3_flash")
                    .join("model_int8.onnx")
                    .to_string_lossy(),
            )),
            v3_scaler_path: PathBuf::from(env_str(
                "CHINHO_V3_SCALER_PATH",
                &models_dir
                    .join("chinho_v3_flash")
                    .join("scaler.json")
                    .to_string_lossy(),
            )),
            v3_tokenizer_path: PathBuf::from(env_str(
                "CHINHO_V3_TOKENIZER_PATH",
                &models_dir
                    .join("chinho_v3_flash")
                    .join("tokenizer.model")
                    .to_string_lossy(),
            )),
            tokenizer_path: PathBuf::from(env_str(
                "CHINHO_TOKENIZER_PATH",
                &models_dir.join("tokenizer.model").to_string_lossy(),
            )),
            scaler_path: PathBuf::from(env_str(
                "CHINHO_SCALER_PATH",
                &models_dir.join("scaler.json").to_string_lossy(),
            )),
            static_dir: PathBuf::from(env_str("CHINHO_STATIC_DIR", "static")),
            max_text_bytes: env_parse("CHINHO_MAX_TEXT_BYTES", 100_000),
            max_body_bytes: env_parse("CHINHO_MAX_BODY_BYTES", 128 * 1024),
            max_seq_len: env_parse("CHINHO_MAX_SEQ_LEN", 256),
            min_recommended_words: env_parse("CHINHO_MIN_RECOMMENDED_WORDS", 80),
            max_concurrency: env_parse("CHINHO_MAX_CONCURRENCY", 4),
            ort_intra_threads: env_parse("CHINHO_ORT_THREADS", 2),
            rate_limit_max: env_parse("CHINHO_RATE_LIMIT_MAX", 30),
            rate_limit_window_secs: env_parse("CHINHO_RATE_LIMIT_WINDOW_SECS", 60),
            decision_threshold: env_parse("CHINHO_THRESHOLD", 0.65),
            cors_origins: env_str("CHINHO_CORS_ORIGINS", "*"),
        }
    }
}

fn env_str(key: &str, default: &str) -> String {
    env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn env_parse<T: std::str::FromStr>(key: &str, default: T) -> T {
    env::var(key)
        .ok()
        .and_then(|s| s.trim().parse::<T>().ok())
        .unwrap_or(default)
}
