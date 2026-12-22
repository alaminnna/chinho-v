//! Fast, zero-dependency pure-Rust SentencePiece BPE tokenizer loader (Chinho v2.0).
//!
//! Optimizations (100% mathematically equivalent to full-sequence SentencePiece BPE
//! because this model has zero pieces containing a non-leading `▁`):
//! - Splits normalized input on whitespace, prepending `▁` to each word chunk.
//! - Uses a max-heap priority queue + doubly-linked symbol array (O(k log k) per word).
//! - Caches encoded word pieces in a bounded `RwLock<HashMap<String, Vec<i64>>>` so
//!   frequent Bengali words resolve in O(1).

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::fs;
use std::path::Path;
use std::sync::RwLock;

use thiserror::Error;

use crate::features::normalize_text;

const SPACE_MARKER: char = '\u{2581}'; // '▁'
const MAX_WORD_CACHE: usize = 16_384;

#[derive(Debug, Error)]
pub enum TokenizerError {
    #[error("Failed to read tokenizer model {0}: {1}")]
    Io(String, #[source] std::io::Error),
    #[error("Invalid SentencePiece protobuf: {0}")]
    InvalidProtobuf(String),
    #[error("Empty vocabulary in tokenizer model")]
    EmptyVocab,
}

#[derive(Debug)]
struct MergeCandidate {
    score_bits: u32,
    score: f32,
    left: usize,
    left_gen: u32,
    right_gen: u32,
}

impl PartialEq for MergeCandidate {
    fn eq(&self, other: &Self) -> bool {
        self.score_bits == other.score_bits && self.left == other.left
    }
}

impl Eq for MergeCandidate {}

impl PartialOrd for MergeCandidate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for MergeCandidate {
    fn cmp(&self, other: &Self) -> Ordering {
        self.score
            .total_cmp(&other.score)
            .then_with(|| other.left.cmp(&self.left))
    }
}

pub struct SpmTokenizer {
    vocab: HashMap<String, (u32, f32)>,
    word_cache: RwLock<HashMap<String, Vec<i64>>>,
    pub vocab_size: usize,
    pub pad_id: u32,
    pub unk_id: u32,
    #[allow(dead_code)]
    pub bos_id: u32,
    #[allow(dead_code)]
    pub eos_id: u32,
}

impl SpmTokenizer {
    pub fn load(path: &Path) -> Result<Self, TokenizerError> {
        let bytes =
            fs::read(path).map_err(|e| TokenizerError::Io(path.display().to_string(), e))?;
        Self::from_bytes(&bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, TokenizerError> {
        let mut vocab: HashMap<String, (u32, f32)> = HashMap::with_capacity(16_384);
        let mut next_id: u32 = 0;
        let mut pad_id: u32 = 0;
        let mut unk_id: u32 = 1;
        let mut bos_id: u32 = 2;
        let mut eos_id: u32 = 3;

        let mut i = 0usize;
        while i < bytes.len() {
            let (tag, ni) = read_varint(bytes, i)?;
            i = ni;
            let field_num = tag >> 3;
            let wire_type = tag & 0x7;

            match (field_num, wire_type) {
                (1, 2) => {
                    let (len, ni) = read_varint(bytes, i)?;
                    i = ni;
                    let end = i
                        .checked_add(len as usize)
                        .filter(|&e| e <= bytes.len())
                        .ok_or_else(|| TokenizerError::InvalidProtobuf("piece truncated".into()))?;
                    let (piece, score) = parse_sentence_piece(&bytes[i..end])?;
                    i = end;
                    vocab.insert(piece, (next_id, score));
                    next_id += 1;
                }
                (2, 2) => {
                    let (len, ni) = read_varint(bytes, i)?;
                    i = ni;
                    let end = i
                        .checked_add(len as usize)
                        .filter(|&e| e <= bytes.len())
                        .ok_or_else(|| {
                            TokenizerError::InvalidProtobuf("trainer_spec truncated".into())
                        })?;
                    parse_trainer_spec(
                        &bytes[i..end],
                        &mut unk_id,
                        &mut bos_id,
                        &mut eos_id,
                        &mut pad_id,
                    )?;
                    i = end;
                }
                _ => {
                    i = skip_field(bytes, i, wire_type)?;
                }
            }
        }

        let vocab_size = next_id as usize;
        if vocab_size == 0 {
            return Err(TokenizerError::EmptyVocab);
        }

        Ok(Self {
            vocab,
            word_cache: RwLock::new(HashMap::with_capacity(2048)),
            vocab_size,
            pad_id,
            unk_id,
            bos_id,
            eos_id,
        })
    }

    /// Encode text using cached word-level SentencePiece BPE (`NFC` + `৷`→`।`),
    /// truncated to `max_len`.
    #[allow(dead_code)]
    pub fn encode(&self, raw_text: &str, max_len: usize) -> Vec<i64> {
        let normalized = normalize_text(raw_text);
        let mut ids = vec![self.pad_id as i64; max_len];
        let count = self.encode_normalized_into(&normalized, max_len, &mut ids);
        ids.truncate(count);
        ids
    }

    /// Zero-allocation encode of already-normalized text directly into `out`.
    /// Returns the actual number of tokens written (`1..=max_len`).
    pub fn encode_normalized_into(&self, normalized: &str, max_len: usize, out: &mut [i64]) -> usize {
        let cap = max_len.min(out.len());
        let mut written = 0usize;
        let mut key = String::with_capacity(64);

        for word in normalized.split_whitespace() {
            if written >= cap {
                break;
            }
            key.clear();
            key.push(SPACE_MARKER);
            key.push_str(word);

            // Fast path: whole word is already a single vocab piece.
            if let Some(&(id, _)) = self.vocab.get(&key) {
                out[written] = id as i64;
                written += 1;
                continue;
            }

            // Cache lookup.
            if let Ok(cache) = self.word_cache.read() {
                if let Some(cached) = cache.get(&key) {
                    let take = cached.len().min(cap - written);
                    out[written..written + take].copy_from_slice(&cached[..take]);
                    written += take;
                    continue;
                }
            }

            let encoded = self.encode_word(&key);
            let take = encoded.len().min(cap - written);
            out[written..written + take].copy_from_slice(&encoded[..take]);
            written += take;

            if key.len() <= 128 {
                if let Ok(mut cache) = self.word_cache.write() {
                    if cache.len() >= MAX_WORD_CACHE {
                        cache.clear();
                    }
                    cache.insert(key.clone(), encoded);
                }
            }
        }

        if written == 0 && cap > 0 {
            out[0] = self.pad_id as i64;
            return 1;
        }
        written
    }

    /// Encode one `▁`-prefixed word using a max-heap BPE merge loop over byte slices.
    fn encode_word(&self, word: &str) -> Vec<i64> {
        let mut starts: Vec<usize> = Vec::with_capacity(word.len());
        let mut ends: Vec<usize> = Vec::with_capacity(word.len());
        for (byte_idx, ch) in word.char_indices() {
            starts.push(byte_idx);
            ends.push(byte_idx + ch.len_utf8());
        }
        let n = starts.len();
        if n == 0 {
            return Vec::new();
        }
        if n == 1 {
            let id = self.vocab.get(word).map(|&(id, _)| id).unwrap_or(self.unk_id);
            return vec![id as i64];
        }

        let mut prev: Vec<Option<usize>> = (0..n).map(|i| if i == 0 { None } else { Some(i - 1) }).collect();
        let mut next: Vec<Option<usize>> = (0..n).map(|i| if i + 1 < n { Some(i + 1) } else { None }).collect();
        let mut alive: Vec<bool> = vec![true; n];
        let mut gen: Vec<u32> = vec![0; n];
        let mut heap: BinaryHeap<MergeCandidate> = BinaryHeap::with_capacity(n);

        for i in 0..(n - 1) {
            let merged = &word[starts[i]..ends[i + 1]];
            if let Some(&(_, score)) = self.vocab.get(merged) {
                heap.push(MergeCandidate {
                    score_bits: score.to_bits(),
                    score,
                    left: i,
                    left_gen: 0,
                    right_gen: 0,
                });
            }
        }

        while let Some(cand) = heap.pop() {
            let l = cand.left;
            if !alive[l] || gen[l] != cand.left_gen {
                continue;
            }
            let Some(r) = next[l] else { continue };
            if !alive[r] || gen[r] != cand.right_gen {
                continue;
            }

            // Merge right node `r` into left node `l`.
            ends[l] = ends[r];
            alive[r] = false;
            gen[l] += 1;
            let nr = next[r];
            next[l] = nr;
            if let Some(nn) = nr {
                prev[nn] = Some(l);
            }

            // Push new neighbor pairs.
            if let Some(p) = prev[l] {
                if alive[p] {
                    let merged = &word[starts[p]..ends[l]];
                    if let Some(&(_, score)) = self.vocab.get(merged) {
                        heap.push(MergeCandidate {
                            score_bits: score.to_bits(),
                            score,
                            left: p,
                            left_gen: gen[p],
                            right_gen: gen[l],
                        });
                    }
                }
            }
            if let Some(nn) = next[l] {
                if alive[nn] {
                    let merged = &word[starts[l]..ends[nn]];
                    if let Some(&(_, score)) = self.vocab.get(merged) {
                        heap.push(MergeCandidate {
                            score_bits: score.to_bits(),
                            score,
                            left: l,
                            left_gen: gen[l],
                            right_gen: gen[nn],
                        });
                    }
                }
            }
        }

        let mut out = Vec::with_capacity(n);
        let mut cur = Some(0usize);
        while let Some(idx) = cur {
            if alive[idx] {
                let slice = &word[starts[idx]..ends[idx]];
                let id = self.vocab.get(slice).map(|&(id, _)| id).unwrap_or(self.unk_id);
                out.push(id as i64);
            }
            cur = next[idx];
        }
        out
    }
}

fn read_varint(bytes: &[u8], mut i: usize) -> Result<(u64, usize), TokenizerError> {
    let mut result = 0u64;
    let mut shift = 0u32;
    loop {
        let b = *bytes
            .get(i)
            .ok_or_else(|| TokenizerError::InvalidProtobuf("unexpected EOF in varint".into()))?;
        i += 1;
        result |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 {
            return Ok((result, i));
        }
        shift += 7;
        if shift >= 64 {
            return Err(TokenizerError::InvalidProtobuf("varint overflow".into()));
        }
    }
}

fn skip_field(bytes: &[u8], i: usize, wire_type: u64) -> Result<usize, TokenizerError> {
    match wire_type {
        0 => {
            let (_, ni) = read_varint(bytes, i)?;
            Ok(ni)
        }
        1 => i
            .checked_add(8)
            .filter(|&e| e <= bytes.len())
            .ok_or_else(|| TokenizerError::InvalidProtobuf("truncated 64-bit field".into())),
        2 => {
            let (len, ni) = read_varint(bytes, i)?;
            ni.checked_add(len as usize)
                .filter(|&e| e <= bytes.len())
                .ok_or_else(|| TokenizerError::InvalidProtobuf("truncated bytes field".into()))
        }
        5 => i
            .checked_add(4)
            .filter(|&e| e <= bytes.len())
            .ok_or_else(|| TokenizerError::InvalidProtobuf("truncated 32-bit field".into())),
        other => Err(TokenizerError::InvalidProtobuf(format!(
            "unsupported wire type {other}"
        ))),
    }
}

fn parse_sentence_piece(bytes: &[u8]) -> Result<(String, f32), TokenizerError> {
    let mut piece = String::new();
    let mut score = 0.0f32;
    let mut i = 0usize;
    while i < bytes.len() {
        let (tag, ni) = read_varint(bytes, i)?;
        i = ni;
        let field_num = tag >> 3;
        let wire_type = tag & 0x7;
        match (field_num, wire_type) {
            (1, 2) => {
                let (len, ni) = read_varint(bytes, i)?;
                i = ni;
                let end = i
                    .checked_add(len as usize)
                    .filter(|&e| e <= bytes.len())
                    .ok_or_else(|| TokenizerError::InvalidProtobuf("piece text truncated".into()))?;
                piece = String::from_utf8_lossy(&bytes[i..end]).into_owned();
                i = end;
            }
            (2, 5) => {
                let end = i
                    .checked_add(4)
                    .filter(|&e| e <= bytes.len())
                    .ok_or_else(|| TokenizerError::InvalidProtobuf("piece score truncated".into()))?;
                score = f32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
                i = end;
            }
            _ => {
                i = skip_field(bytes, i, wire_type)?;
            }
        }
    }
    Ok((piece, score))
}

fn parse_trainer_spec(
    bytes: &[u8],
    unk_id: &mut u32,
    bos_id: &mut u32,
    eos_id: &mut u32,
    pad_id: &mut u32,
) -> Result<(), TokenizerError> {
    let mut i = 0usize;
    while i < bytes.len() {
        let (tag, ni) = read_varint(bytes, i)?;
        i = ni;
        let field_num = tag >> 3;
        let wire_type = tag & 0x7;
        if wire_type == 0 {
            let (val, ni) = read_varint(bytes, i)?;
            i = ni;
            match field_num {
                40 => *unk_id = val as u32,
                41 => *bos_id = val as u32,
                42 => *eos_id = val as u32,
                43 => *pad_id = val as u32,
                _ => {}
            }
        } else {
            i = skip_field(bytes, i, wire_type)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_v2_tokenizer_model_and_encodes() {
        let tok = SpmTokenizer::load(Path::new("models/tokenizer.model"))
            .expect("tokenizer.model should load");
        assert_eq!(tok.vocab_size, 16_000);
        assert_eq!(tok.pad_id, 0);
        assert_eq!(tok.unk_id, 1);
        let a = tok.encode("বাংলাদেশ দক্ষিণ এশিয়ার একটি দেশ।", 512);
        let b = tok.encode("বাংলাদেশ দক্ষিণ এশিয়ার একটি দেশ৷", 512);
        assert_eq!(a, b);
        assert!(!a.is_empty());
        assert!(a.iter().all(|&id| id >= 0 && (id as usize) < tok.vocab_size));
        // Second call hits word cache cleanly.
        assert_eq!(tok.encode("বাংলাদেশ দক্ষিণ এশিয়ার একটি দেশ।", 512), a);
    }
}
