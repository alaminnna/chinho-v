//! Dual-model ONNX Runtime (`ort`) + pure-Rust SentencePiece BPE inference engine.
//!
//! Hot-loads BOTH models at startup into `Arc<AppState>` for 0ms switching:
//!   - `v3-flash` (default): 4.20 MB distilled INT8 ONNX (`csebuetnlp/banglabert` student)
//!   - `v2`:                 7.27 MB balanced INT8 ONNX (stronger Banglish & Poetry)
//!
//! CPU Latency Optimizations:
//!   - `GraphOptimizationLevel::Level3` (full operator fusion)
//!   - `with_parallel_execution(false)` (`ExecutionMode::Sequential`)
//!   - `with_inter_threads(1)` + `with_intra_threads(cfg.ort_intra_threads)`
//!   - Reusable pre-allocated tensor buffers inside each `ModelSlot`
//!   - Note: both exported `.onnx` graphs have fixed `seq_len = 256` baked in, so
//!     sequences are padded/truncated to `256` inside the pre-allocated buffer.

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use ndarray::ArrayView2;
use ort::environment::Environment;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::TensorRef;
use thiserror::Error;

use crate::config::AppConfig;
use crate::features::{
    extract_features_normalized, normalize_text, FeatureScaler, ScalerError, NUM_FEATURES,
};
use crate::tokenizer::{SpmTokenizer, TokenizerError};

#[derive(Debug, Error)]
pub enum InferenceError {
    #[error("Tokenizer error: {0}")]
    Tokenizer(#[from] TokenizerError),
    #[error("ONNX Runtime error: {0}")]
    Ort(String),
    #[error("Scaler error: {0}")]
    Scaler(#[from] ScalerError),
    #[error("IO error reading {0}: {1}")]
    Io(String, #[source] std::io::Error),
    #[error("Unknown model '{0}'. Expected 'v4', 'v3', 'v3-flash', or 'v2'.")]
    UnknownModel(String),
    #[error("Lock poisoned during inference")]
    LockPoisoned,
    #[error("Unexpected ONNX output tensor shape")]
    BadOutputShape,
}

#[derive(Debug, Clone)]
pub struct PredictionOutput {
    pub model_used: &'static str,
    pub model_label: &'static str,
    pub probability: f64,
    pub label: &'static str,
    pub threshold_used: f64,
    pub confidence_tier: &'static str,
    pub word_count: usize,
    pub sentence_count: usize,
    pub char_count: usize,
    pub token_count: usize,
    pub burstiness_cv: f64,
    pub type_token_ratio: f64,
    pub punctuation_ratio: f64,
    pub bengali_char_ratio: f64,
    pub latin_char_ratio: f64,
    pub digit_ratio: f64,
    pub latency_ms: f64,
}

struct SessionBuffers {
    session: Session,
    ids_buf: Vec<i64>,
    mask_buf: Vec<i64>,
    style_buf: Vec<f32>,
}

pub struct ModelSlot {
    pub id: &'static str,
    pub label: &'static str,
    inner: Mutex<SessionBuffers>,
    tokenizer: SpmTokenizer,
    pub scaler: FeatureScaler,
    pub model_size_bytes: u64,
    pub vocab_size: usize,
    pub max_seq_len: usize,
}

impl ModelSlot {
    fn load(
        env: &Environment,
        id: &'static str,
        label: &'static str,
        model_path: &Path,
        scaler_path: &Path,
        tokenizer_path: &Path,
        max_seq_len: usize,
        intra_threads: usize,
    ) -> Result<Self, InferenceError> {
        let model_size_bytes = fs::metadata(model_path)
            .map_err(|e| InferenceError::Io(model_path.display().to_string(), e))?
            .len();

        let scaler = FeatureScaler::load(scaler_path)?;
        let tokenizer = SpmTokenizer::load(tokenizer_path)?;
        let vocab_size = tokenizer.vocab_size;

        let mut builder = Session::builder(env)
            .map_err(|e| InferenceError::Ort(e.to_string()))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| InferenceError::Ort(e.to_string()))?
            .with_memory_pattern(true)
            .map_err(|e| InferenceError::Ort(e.to_string()))?
            .with_parallel_execution(false)
            .map_err(|e| InferenceError::Ort(e.to_string()))?
            .with_inter_threads(1)
            .map_err(|e| InferenceError::Ort(e.to_string()))?;

        if intra_threads > 0 {
            builder = builder
                .with_intra_threads(intra_threads)
                .map_err(|e| InferenceError::Ort(e.to_string()))?;
        }

        let mut session = builder
            .commit_from_file(model_path)
            .map_err(|e| InferenceError::Ort(e.to_string()))?;

        let ids_buf = vec![tokenizer.pad_id as i64; max_seq_len];
        let mask_buf = vec![0i64; max_seq_len];
        let style_buf = vec![0.0f32; NUM_FEATURES];

        // Startup warmup (4 dummy inferences) so the first live request avoids cold ORT init.
        for _ in 0..4 {
            let ids_view = ArrayView2::from_shape((1, max_seq_len), &ids_buf)
                .map_err(|_| InferenceError::BadOutputShape)?;
            let mask_view = ArrayView2::from_shape((1, max_seq_len), &mask_buf)
                .map_err(|_| InferenceError::BadOutputShape)?;
            let style_view = ArrayView2::from_shape((1, NUM_FEATURES), &style_buf)
                .map_err(|_| InferenceError::BadOutputShape)?;
            let ids_val =
                TensorRef::from_array_view(ids_view).map_err(|e| InferenceError::Ort(e.to_string()))?;
            let mask_val = TensorRef::from_array_view(mask_view)
                .map_err(|e| InferenceError::Ort(e.to_string()))?;
            let style_val = TensorRef::from_array_view(style_view)
                .map_err(|e| InferenceError::Ort(e.to_string()))?;
            let _ = session.run(ort::inputs![
                "input_ids" => ids_val,
                "attention_mask" => mask_val,
                "style_features" => style_val,
            ]);
        }

        Ok(Self {
            id,
            label,
            inner: Mutex::new(SessionBuffers {
                session,
                ids_buf,
                mask_buf,
                style_buf,
            }),
            tokenizer,
            scaler,
            model_size_bytes,
            vocab_size,
            max_seq_len,
        })
    }

    fn run_inference(
        &self,
        text: &str,
        base_threshold: f64,
        min_recommended_words: usize,
    ) -> Result<PredictionOutput, InferenceError> {
        let start = Instant::now();

        // Normalize ONCE per request and share across stylometry + tokenizer.
        let normalized = normalize_text(text);
        let stats = extract_features_normalized(&normalized);
        let scaled = self.scaler.transform(&stats.features);

        // Dynamic threshold guardrail: v4 uses 0.50 on 80+ words, 0.65 on short (<80 words).
        let threshold = if self.id == "v4" {
            if stats.word_count < min_recommended_words {
                0.65
            } else {
                0.50
            }
        } else {
            base_threshold
        };

        let seq_len = self.max_seq_len;
        let pad_id = self.tokenizer.pad_id as i64;

        let (logit, actual_token_count) = {
            let mut guard = self.inner.lock().map_err(|_| InferenceError::LockPoisoned)?;
            let SessionBuffers {
                session,
                ids_buf,
                mask_buf,
                style_buf,
            } = &mut *guard;
            ids_buf.fill(pad_id);
            let actual_tokens = self
                .tokenizer
                .encode_normalized_into(&normalized, seq_len, ids_buf);
            mask_buf[..actual_tokens].fill(1);
            mask_buf[actual_tokens..].fill(0);
            style_buf.copy_from_slice(&scaled);

            // Zero-copy TensorRef views directly over the pre-allocated buffers.
            let ids_view = ArrayView2::from_shape((1, seq_len), ids_buf.as_slice())
                .map_err(|_| InferenceError::BadOutputShape)?;
            let mask_view = ArrayView2::from_shape((1, seq_len), mask_buf.as_slice())
                .map_err(|_| InferenceError::BadOutputShape)?;
            let style_view = ArrayView2::from_shape((1, NUM_FEATURES), style_buf.as_slice())
                .map_err(|_| InferenceError::BadOutputShape)?;

            let ids_val = TensorRef::from_array_view(ids_view)
                .map_err(|e| InferenceError::Ort(e.to_string()))?;
            let mask_val = TensorRef::from_array_view(mask_view)
                .map_err(|e| InferenceError::Ort(e.to_string()))?;
            let style_val = TensorRef::from_array_view(style_view)
                .map_err(|e| InferenceError::Ort(e.to_string()))?;

            let outputs = session
                .run(ort::inputs![
                    "input_ids" => ids_val,
                    "attention_mask" => mask_val,
                    "style_features" => style_val,
                ])
                .map_err(|e| InferenceError::Ort(e.to_string()))?;
            let view = outputs["logits"]
                .try_extract_array::<f32>()
                .map_err(|e| InferenceError::Ort(e.to_string()))?;
            let l = view
                .iter()
                .next()
                .copied()
                .ok_or(InferenceError::BadOutputShape)? as f64;
            (l, actual_tokens)
        };

        let probability = sigmoid(logit);
        let label = if probability >= threshold {
            "AI"
        } else {
            "HUMAN"
        };

        Ok(PredictionOutput {
            model_used: self.id,
            model_label: self.label,
            probability,
            label,
            threshold_used: threshold,
            confidence_tier: confidence_tier(probability, threshold),
            word_count: stats.word_count,
            sentence_count: stats.sentence_count,
            char_count: stats.char_count,
            token_count: actual_token_count,
            burstiness_cv: stats.burstiness_cv,
            type_token_ratio: stats.type_token_ratio,
            punctuation_ratio: stats.punctuation_ratio,
            bengali_char_ratio: stats.bengali_char_ratio,
            latin_char_ratio: stats.latin_char_ratio,
            digit_ratio: stats.digit_ratio,
            latency_ms: start.elapsed().as_secs_f64() * 1000.0,
        })
    }
}

pub struct ChinhoEngine {
    pub v4: ModelSlot,
    pub v3_flash: ModelSlot,
    pub v2: ModelSlot,
    pub threshold: f64,
    pub min_recommended_words: usize,
    pub max_seq_len: usize,
}

impl ChinhoEngine {
    pub fn load(cfg: &AppConfig) -> Result<Self, InferenceError> {
        let env = ort::init()
            .with_name("chinho")
            .build()
            .map_err(|e| InferenceError::Ort(e.to_string()))?;
        let v4 = ModelSlot::load(
            &env,
            "v4",
            "Chinho v4 (6.79 MB)",
            &cfg.v4_model_path,
            &cfg.v4_scaler_path,
            &cfg.v4_tokenizer_path,
            cfg.max_seq_len,
            cfg.ort_intra_threads,
        )?;
        let v3_flash = ModelSlot::load(
            &env,
            "v3",
            "Chinho v3 Flash (4.20 MB)",
            &cfg.v3_model_path,
            &cfg.v3_scaler_path,
            &cfg.v3_tokenizer_path,
            cfg.max_seq_len,
            cfg.ort_intra_threads,
        )?;
        let v2 = ModelSlot::load(
            &env,
            "v2",
            "Chinho v2 (7.27 MB)",
            &cfg.model_path,
            &cfg.scaler_path,
            &cfg.tokenizer_path,
            cfg.max_seq_len,
            cfg.ort_intra_threads,
        )?;
        Ok(Self {
            v4,
            v3_flash,
            v2,
            threshold: cfg.decision_threshold,
            min_recommended_words: cfg.min_recommended_words,
            max_seq_len: cfg.max_seq_len,
        })
    }

    pub fn predict(
        &self,
        text: &str,
        model_choice: Option<&str>,
    ) -> Result<PredictionOutput, InferenceError> {
        let key = model_choice
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());
        let slot = match key.as_deref() {
            None | Some("v4") | Some("v4-recommended") => &self.v4,
            Some("v3") | Some("v3-flash") => &self.v3_flash,
            Some("v2") | Some("v2-balanced") => &self.v2,
            Some(other) => return Err(InferenceError::UnknownModel(other.to_string())),
        };
        slot.run_inference(text, self.threshold, self.min_recommended_words)
    }
}

#[inline]
fn sigmoid(x: f64) -> f64 {
    if x >= 0.0 {
        1.0 / (1.0 + (-x).exp())
    } else {
        let e = x.exp();
        e / (1.0 + e)
    }
}

#[inline]
fn confidence_tier(prob: f64, threshold: f64) -> &'static str {
    let dist = (prob - threshold).abs();
    if dist >= 0.25 {
        "HIGH"
    } else if dist >= 0.10 {
        "MEDIUM"
    } else {
        "LOW"
    }
}
