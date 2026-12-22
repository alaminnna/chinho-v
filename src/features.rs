//! Exact Rust port of Chinho v2.0 stylometric feature extractor (28 length-debiased features).
//!
//! Changes from v1 → v2:
//! - Removed the 3 raw length shortcuts: `log_char_count`, `log_word_count`, `log_sentence_count`.
//! - Applies Unicode NFC normalization AND replaces alternative Bengali danda `৷` (U+09F7)
//!   with standard danda `।` (U+0964) before both feature extraction and tokenization.
//! - Uses `scaler.json` v2.0 (`clip = 6.0`, `std_floor = 1e-4`, fit on 96,000 train rows).

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;
use thiserror::Error;
use unicode_normalization::UnicodeNormalization;

pub const FEATURES_VERSION: &str = "2.0";
pub const NUM_FEATURES: usize = 28;
const STD_FLOOR: f64 = 1e-4;
const LONG_WORD_CHARS: usize = 8;

/// Exact order matching `models/scaler.json` (`version = "2.0"`).
pub const FEATURE_NAMES: [&str; NUM_FEATURES] = [
    // word shape
    "avg_word_len",
    "std_word_len",
    "long_word_ratio",
    // sentence structure / burstiness (raw log_sentence_count dropped)
    "avg_sentence_len",
    "std_sentence_len",
    "log_var_sentence_len",
    "burstiness_cv",
    "max_sentence_len_ratio",
    "log_paragraph_count",
    // lexical diversity
    "type_token_ratio",
    "root_ttr",
    "hapax_ratio",
    // punctuation (per word)
    "danda_ratio",
    "comma_ratio",
    "question_ratio",
    "exclaim_ratio",
    "dash_ratio",
    "quote_ratio",
    "colon_semicolon_ratio",
    "paren_ratio",
    "ellipsis_ratio",
    // repetition / entropy
    "unigram_entropy",
    "norm_unigram_entropy",
    "top_word_ratio",
    "repeated_bigram_ratio",
    // script composition (per non-space char)
    "bengali_char_ratio",
    "latin_char_ratio",
    "digit_ratio",
];

/// Unicode NFC normalization + alternative danda `৷` (U+09F7) → standard danda `।` (U+0964).
pub fn normalize_text(raw_text: &str) -> String {
    raw_text
        .nfc()
        .map(|ch| if ch == '\u{09F7}' { '\u{0964}' } else { ch })
        .collect()
}

#[inline]
fn is_punct(ch: char) -> bool {
    matches!(
        ch,
        '।' | '॥'
            | ','
            | ';'
            | ':'
            | '?'
            | '!'
            | '-'
            | '—'
            | '–'
            | '―'
            | '\''
            | '"'
            | '“'
            | '”'
            | '‘'
            | '’'
            | '«'
            | '»'
            | '('
            | ')'
            | '['
            | ']'
            | '{'
            | '}'
            | '.'
            | '…'
            | '/'
            | '\\'
            | '|'
            | '*'
    )
}

#[inline]
fn is_sentence_delim(ch: char) -> bool {
    matches!(ch, '।' | '॥' | '?' | '!')
}

#[inline]
fn is_danda(ch: char) -> bool {
    matches!(ch, '।' | '॥')
}

#[inline]
fn is_dash(ch: char) -> bool {
    matches!(ch, '-' | '—' | '–' | '―')
}

#[inline]
fn is_quote(ch: char) -> bool {
    matches!(ch, '\'' | '"' | '“' | '”' | '‘' | '’' | '«' | '»')
}

#[inline]
fn is_colon_semi(ch: char) -> bool {
    matches!(ch, ':' | ';')
}

#[inline]
fn is_paren(ch: char) -> bool {
    matches!(ch, '(' | ')' | '[' | ']' | '{' | '}')
}

#[inline]
fn is_bengali(ch: char) -> bool {
    ('\u{0980}'..='\u{09FF}').contains(&ch)
}

#[inline]
fn is_bengali_digit(ch: char) -> bool {
    ('\u{09E6}'..='\u{09EF}').contains(&ch)
}

#[inline]
fn safe_div(num: f64, den: f64) -> f64 {
    if den > 0.0 {
        num / den
    } else {
        0.0
    }
}

fn mean_std(values: &[f64]) -> (f64, f64) {
    let n = values.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    let mean = values.iter().sum::<f64>() / (n as f64);
    if n == 1 {
        return (mean, 0.0);
    }
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n as f64);
    (mean, var.max(0.0).sqrt())
}

fn extract_words(text: &str) -> Vec<&str> {
    text.split_whitespace()
        .map(|tok| tok.trim_matches(is_punct))
        .filter(|w| !w.is_empty())
        .collect()
}

fn count_non_empty_paragraphs(text: &str) -> usize {
    let mut paragraphs = 0usize;
    let mut current_has_non_ws = false;
    let mut saw_newline = false;
    let mut blank_break = false;

    for ch in text.chars() {
        if ch == '\n' {
            if saw_newline {
                blank_break = true;
            }
            saw_newline = true;
        } else if ch.is_whitespace() {
            // Preserve newline state across horizontal whitespace / CR.
        } else {
            if blank_break && current_has_non_ws {
                paragraphs += 1;
            }
            saw_newline = false;
            blank_break = false;
            current_has_non_ws = true;
        }
    }
    if current_has_non_ws {
        paragraphs += 1;
    }
    paragraphs
}

#[derive(Debug, Clone)]
pub struct ExtractedStats {
    pub features: [f32; NUM_FEATURES],
    pub word_count: usize,
    pub sentence_count: usize,
    pub char_count: usize,
    pub burstiness_cv: f64,
    pub type_token_ratio: f64,
    pub punctuation_ratio: f64,
    pub bengali_char_ratio: f64,
    pub latin_char_ratio: f64,
    pub digit_ratio: f64,
}

/// Extract the raw (unscaled) 28-dim v2 feature vector plus human-readable signals.
pub fn extract_features_with_stats(raw_text: &str) -> ExtractedStats {
    let text = normalize_text(raw_text);
    extract_features_normalized(&text)
}

/// Same as `extract_features_with_stats`, but avoids re-normalizing text that is
/// already NFC-normalized with `৷` → `।`.
pub fn extract_features_normalized(text: &str) -> ExtractedStats {
    let mut f = [0.0f64; NUM_FEATURES];

    let words = extract_words(&text);
    let n_words = words.len();
    let n_words_f = n_words as f64;
    let char_count = text.chars().count();

    // --- 0..3: word shape ---
    let word_lens: Vec<f64> = words.iter().map(|w| w.chars().count() as f64).collect();
    let (wl_mean, wl_std) = mean_std(&word_lens);
    f[0] = wl_mean;
    f[1] = wl_std;
    let n_long = words
        .iter()
        .filter(|w| w.chars().count() >= LONG_WORD_CHARS)
        .count() as f64;
    f[2] = safe_div(n_long, n_words_f);

    // --- 3..9: sentence structure / burstiness ---
    let mut sent_lens: Vec<f64> = text
        .split(is_sentence_delim)
        .map(|s| extract_words(s).len())
        .filter(|&l| l > 0)
        .map(|l| l as f64)
        .collect();
    if sent_lens.is_empty() && n_words > 0 {
        sent_lens.push(n_words_f);
    }
    let sentence_count = sent_lens.len();
    let (sl_mean, sl_std) = mean_std(&sent_lens);
    f[3] = sl_mean;
    f[4] = sl_std;
    f[5] = (sl_std * sl_std).ln_1p();
    f[6] = safe_div(sl_std, sl_mean);
    let max_sl = sent_lens.iter().copied().fold(0.0f64, f64::max);
    f[7] = if sentence_count > 0 {
        safe_div(max_sl, sl_mean)
    } else {
        0.0
    };
    f[8] = (count_non_empty_paragraphs(&text) as f64).ln_1p();

    // --- 9..12: lexical diversity ---
    let mut counts: HashMap<&str, usize> = HashMap::with_capacity(n_words);
    for &w in &words {
        *counts.entry(w).or_insert(0) += 1;
    }
    let n_types = counts.len();
    let n_types_f = n_types as f64;
    f[9] = safe_div(n_types_f, n_words_f);
    f[10] = if n_words > 0 {
        safe_div(n_types_f, n_words_f.sqrt())
    } else {
        0.0
    };
    let hapax = counts.values().filter(|&&c| c == 1).count() as f64;
    f[11] = safe_div(hapax, n_words_f);

    // --- 12..21: punctuation (per word) & 25..28: script composition ---
    let mut c_danda = 0usize;
    let mut c_comma = 0usize;
    let mut c_question = 0usize;
    let mut c_exclaim = 0usize;
    let mut c_dash = 0usize;
    let mut c_quote = 0usize;
    let mut c_colon = 0usize;
    let mut c_paren = 0usize;
    let mut c_ellipsis_char = 0usize;
    let mut total_punct = 0usize;

    let mut n_chars_nospace = 0usize;
    let mut n_bn = 0usize;
    let mut n_lat = 0usize;
    let mut n_dig = 0usize;

    for ch in text.chars() {
        if is_punct(ch) {
            total_punct += 1;
        }
        if is_danda(ch) {
            c_danda += 1;
        } else if ch == ',' {
            c_comma += 1;
        } else if ch == '?' {
            c_question += 1;
        } else if ch == '!' {
            c_exclaim += 1;
        } else if is_dash(ch) {
            c_dash += 1;
        } else if is_quote(ch) {
            c_quote += 1;
        } else if is_colon_semi(ch) {
            c_colon += 1;
        } else if is_paren(ch) {
            c_paren += 1;
        } else if ch == '…' {
            c_ellipsis_char += 1;
        }

        if !ch.is_whitespace() {
            n_chars_nospace += 1;
            if is_bengali(ch) {
                n_bn += 1;
                if is_bengali_digit(ch) {
                    n_dig += 1;
                }
            } else if ch.is_ascii_alphabetic() {
                n_lat += 1;
            } else if ch.is_ascii_digit() {
                n_dig += 1;
            }
        }
    }

    let c_ellipsis = c_ellipsis_char + text.matches("...").count();
    f[12] = safe_div(c_danda as f64, n_words_f);
    f[13] = safe_div(c_comma as f64, n_words_f);
    f[14] = safe_div(c_question as f64, n_words_f);
    f[15] = safe_div(c_exclaim as f64, n_words_f);
    f[16] = safe_div(c_dash as f64, n_words_f);
    f[17] = safe_div(c_quote as f64, n_words_f);
    f[18] = safe_div(c_colon as f64, n_words_f);
    f[19] = safe_div(c_paren as f64, n_words_f);
    f[20] = safe_div(c_ellipsis as f64, n_words_f);

    // --- 21..25: repetition / entropy ---
    if n_words > 0 {
        let mut entropy = 0.0f64;
        let mut max_count = 0usize;
        for &c in counts.values() {
            let p = (c as f64) / n_words_f;
            entropy -= p * p.log2();
            if c > max_count {
                max_count = c;
            }
        }
        f[21] = entropy;
        f[22] = if n_types > 1 {
            safe_div(entropy, n_types_f.log2())
        } else {
            0.0
        };
        f[23] = safe_div(max_count as f64, n_words_f);
    }
    if n_words > 1 {
        let mut bigrams: HashMap<(&str, &str), usize> = HashMap::with_capacity(n_words - 1);
        for pair in words.windows(2) {
            *bigrams.entry((pair[0], pair[1])).or_insert(0) += 1;
        }
        let repeated: usize = bigrams.values().copied().filter(|&c| c > 1).sum();
        f[24] = safe_div(repeated as f64, (n_words - 1) as f64);
    }

    // --- 25..28: script composition ---
    if n_chars_nospace > 0 {
        let den = n_chars_nospace as f64;
        f[25] = (n_bn as f64) / den;
        f[26] = (n_lat as f64) / den;
        f[27] = (n_dig as f64) / den;
    }

    let mut out = [0.0f32; NUM_FEATURES];
    for (i, v) in f.iter().enumerate() {
        out[i] = if v.is_finite() { *v as f32 } else { 0.0 };
    }

    ExtractedStats {
        features: out,
        word_count: n_words,
        sentence_count,
        char_count,
        burstiness_cv: f[6],
        type_token_ratio: f[9],
        punctuation_ratio: safe_div(total_punct as f64, n_words_f),
        bengali_char_ratio: f[25],
        latin_char_ratio: f[26],
        digit_ratio: f[27],
    }
}

#[derive(Debug, Error)]
pub enum ScalerError {
    #[error("Failed to read scaler file {0}: {1}")]
    Io(String, #[source] std::io::Error),
    #[error("Failed to parse scaler JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Scaler feature_names mismatch (version {version:?})")]
    FeatureMismatch { version: Option<String> },
    #[error("Scaler mean/std length mismatch: expected {expected}, got mean={mean}, std={std}")]
    ShapeMismatch {
        expected: usize,
        mean: usize,
        std: usize,
    },
}

#[derive(Debug, Deserialize)]
struct RawScaler {
    version: Option<String>,
    feature_names: Vec<String>,
    mean: Vec<f64>,
    std: Vec<f64>,
    #[serde(default = "default_clip")]
    clip: f64,
    #[serde(default)]
    n_samples_fit: usize,
}

fn default_clip() -> f64 {
    6.0
}

#[derive(Debug, Clone)]
pub struct FeatureScaler {
    pub version: String,
    pub mean: [f64; NUM_FEATURES],
    pub std: [f64; NUM_FEATURES],
    pub clip: f64,
    pub n_samples_fit: usize,
}

impl FeatureScaler {
    pub fn load(path: &Path) -> Result<Self, ScalerError> {
        let content =
            fs::read_to_string(path).map_err(|e| ScalerError::Io(path.display().to_string(), e))?;
        let raw: RawScaler = serde_json::from_str(&content)?;
        let expected: Vec<String> = FEATURE_NAMES.iter().map(|s| (*s).to_string()).collect();
        if raw.feature_names != expected {
            return Err(ScalerError::FeatureMismatch {
                version: raw.version,
            });
        }
        if raw.mean.len() != NUM_FEATURES || raw.std.len() != NUM_FEATURES {
            return Err(ScalerError::ShapeMismatch {
                expected: NUM_FEATURES,
                mean: raw.mean.len(),
                std: raw.std.len(),
            });
        }
        let mut mean = [0.0f64; NUM_FEATURES];
        let mut std = [1.0f64; NUM_FEATURES];
        for i in 0..NUM_FEATURES {
            mean[i] = raw.mean[i];
            std[i] = if raw.std[i].abs() < STD_FLOOR {
                1.0
            } else {
                raw.std[i]
            };
        }
        Ok(Self {
            version: raw.version.unwrap_or_else(|| FEATURES_VERSION.to_string()),
            mean,
            std,
            clip: raw.clip,
            n_samples_fit: raw.n_samples_fit,
        })
    }

    pub fn transform(&self, raw: &[f32; NUM_FEATURES]) -> [f32; NUM_FEATURES] {
        let mut out = [0.0f32; NUM_FEATURES];
        for i in 0..NUM_FEATURES {
            let z = (raw[i] as f64 - self.mean[i]) / self.std[i];
            let safe = if z.is_nan() {
                0.0
            } else if z.is_infinite() {
                if z.is_sign_positive() {
                    self.clip
                } else {
                    -self.clip
                }
            } else {
                z
            };
            out[i] = safe.clamp(-self.clip, self.clip) as f32;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_single_word_and_punct_only_are_finite() {
        for s in ["", "   ", "বাংলা", "!!!???।।।৷"] {
            let st = extract_features_with_stats(s);
            assert!(st.features.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn alt_danda_normalized_identically() {
        let a = extract_features_with_stats("আমি বাংলায় গান গাই। তুমি কেমন আছ?");
        let b = extract_features_with_stats("আমি বাংলায় গান গাই৷ তুমি কেমন আছ?");
        assert_eq!(a.sentence_count, b.sentence_count);
        for i in 0..NUM_FEATURES {
            assert!((a.features[i] - b.features[i]).abs() < 1e-6);
        }
    }

    #[test]
    fn scaler_v2_loads_and_clamps_to_six() {
        let sc = FeatureScaler::load(Path::new("models/scaler.json")).expect("scaler v2 loads");
        assert_eq!(sc.version, "2.0");
        assert_eq!(sc.n_samples_fit, 96_000);
        assert!((sc.clip - 6.0).abs() < 1e-9);
        let st = extract_features_with_stats("!!!");
        let z = sc.transform(&st.features);
        assert!(z.iter().all(|&v| v.is_finite() && (-6.0..=6.0).contains(&v)));
    }
}
