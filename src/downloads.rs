//! Safe, streaming model artifact download routes & startup SHA-256 metadata.
//!
//! Uses an explicit allowlist (zero path traversal risk) and streams files directly
//! from disk via `tokio::fs::File` + `ReaderStream`? Zero extra crate deps: we use
//! `tower_http::services::ServeFile` for range-safe, zero-RAM-buffering streaming.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Path as AxumPath, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use serde_json::json;
use tower::ServiceExt;
use tower_http::services::ServeFile;

const BUNDLE_NAME: &str = "chinho_v2_release.zip";
const V3_BUNDLE_NAME: &str = "chinho_v3_release.zip";
const V4_BUNDLE_NAME: &str = "chinho_v4_release.zip";

const ARTIFACT_ALLOWLIST: &[(&str, &str, &str)] = &[
    (
        "model_int8.onnx",
        "application/octet-stream",
        "ONNX INT8 Runtime",
    ),
    ("scaler.json", "application/json", "28-Feature Standard Scaler"),
    (
        "tokenizer.model",
        "application/octet-stream",
        "SentencePiece BPE (16k)",
    ),
    (
        "tokenizer.vocab",
        "text/plain; charset=utf-8",
        "Vocabulary List",
    ),
];

#[derive(Debug, Clone, Serialize)]
pub struct ArtifactInfo {
    pub name: String,
    pub description: String,
    pub size_bytes: u64,
    pub size_human: String,
    pub sha256: String,
    pub download_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelInfoPayload {
    pub version: &'static str,
    pub architecture: &'static str,
    pub quantization: &'static str,
    pub v4_bundle: Option<ArtifactInfo>,
    pub bundle: Option<ArtifactInfo>,
    pub ultra_lite_bundle: Option<ArtifactInfo>,
    pub files: Vec<ArtifactInfo>,
}

#[derive(Clone)]
pub struct DownloadState {
    pub models_dir: PathBuf,
    pub info: Arc<ModelInfoPayload>,
}

impl DownloadState {
    /// Compute file sizes and SHA-256 digests once at startup (never on hot request path).
    pub fn build(models_dir: &Path) -> Self {
        let v4_bundle = build_entry(
            models_dir,
            V4_BUNDLE_NAME,
            "Recommended release bundle (6.79 MB INT8 ONNX + scaler + 16k SentencePiece)",
            "/download/bundle-v4",
        );

        let bundle = build_entry(
            models_dir,
            BUNDLE_NAME,
            "Full runtime bundle (ONNX + scaler + SentencePiece tokenizer)",
            "/download/bundle",
        );

        let ultra_lite_bundle = build_entry(
            models_dir,
            V3_BUNDLE_NAME,
            "Ultra-Lite & Fast runtime bundle (4.20 MB INT8 ONNX + scaler + 16k SentencePiece)",
            "/download/bundle-v3",
        );

        let mut files = Vec::with_capacity(ARTIFACT_ALLOWLIST.len());
        for &(name, _mime, desc) in ARTIFACT_ALLOWLIST {
            if let Some(entry) =
                build_entry(models_dir, name, desc, &format!("/download/{name}"))
            {
                files.push(entry);
            }
        }

        Self {
            models_dir: models_dir.to_path_buf(),
            info: Arc::new(ModelInfoPayload {
                version: env!("CARGO_PKG_VERSION"),
                architecture: "HybridDetector (Transformer + 28 Stylometric Features)",
                quantization: "ONNX Dynamic INT8",
                v4_bundle,
                bundle,
                ultra_lite_bundle,
                files,
            }),
        }
    }
}

fn build_entry(
    models_dir: &Path,
    name: &str,
    desc: &str,
    download_url: &str,
) -> Option<ArtifactInfo> {
    let path = models_dir.join(name);
    let size_bytes = fs::metadata(&path).ok()?.len();
    let sha256 = sha256_file(&path).ok()?;
    Some(ArtifactInfo {
        name: name.to_string(),
        description: desc.to_string(),
        size_bytes,
        size_human: format_bytes(size_bytes),
        sha256,
        download_url: download_url.to_string(),
    })
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.2} MB", (bytes as f64) / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", (bytes as f64) / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub async fn model_info_handler(State(dl): State<DownloadState>) -> impl IntoResponse {
    Json((*dl.info).clone())
}

pub async fn download_v4_bundle_handler(
    State(dl): State<DownloadState>,
    req: Request,
) -> Response {
    serve_attachment(
        dl.models_dir.join(V4_BUNDLE_NAME),
        V4_BUNDLE_NAME,
        "application/zip",
        req,
    )
    .await
}

pub async fn download_bundle_handler(State(dl): State<DownloadState>, req: Request) -> Response {
    serve_attachment(
        dl.models_dir.join(BUNDLE_NAME),
        BUNDLE_NAME,
        "application/zip",
        req,
    )
    .await
}

pub async fn download_v3_bundle_handler(
    State(dl): State<DownloadState>,
    req: Request,
) -> Response {
    serve_attachment(
        dl.models_dir.join(V3_BUNDLE_NAME),
        V3_BUNDLE_NAME,
        "application/zip",
        req,
    )
    .await
}

pub async fn download_artifact_handler(
    State(dl): State<DownloadState>,
    AxumPath(artifact): AxumPath<String>,
    req: Request,
) -> Response {
    // Explicit allowlist lookup prevents any path traversal (e.g. ../Cargo.toml).
    let Some(&(name, mime, _desc)) = ARTIFACT_ALLOWLIST.iter().find(|&&(n, _, _)| n == artifact)
    else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "artifact_not_found",
                "message": "Requested model artifact does not exist."
            })),
        )
            .into_response();
    };

    serve_attachment(dl.models_dir.join(name), name, mime, req).await
}

async fn serve_attachment(path: PathBuf, filename: &str, content_type: &str, req: Request) -> Response {
    if !path.is_file() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "file_missing",
                "message": format!("Artifact '{filename}' is not present on disk.")
            })),
        )
            .into_response();
    }

    // Stream straight from disk without loading the file into RAM.
    let service = ServeFile::new(path);
    match service.oneshot(req.map(|_| Body::empty())).await {
        Ok(res) => {
            let mut resp = res.into_response();
            if let Ok(ct) = HeaderValue::from_str(content_type) {
                resp.headers_mut().insert(header::CONTENT_TYPE, ct);
            }
            if let Ok(cd) = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")) {
                resp.headers_mut().insert(header::CONTENT_DISPOSITION, cd);
            }
            resp
        }
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "error": "stream_error",
                "message": "Failed to stream artifact."
            })),
        )
            .into_response(),
    }
}

// ======================================================================================
// Pure-Rust, zero-dependency FIPS 180-4 SHA-256 (used once at startup on local files)
// ======================================================================================
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl Sha256 {
    fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len += data.len() as u64;
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        self.h[0] = self.h[0].wrapping_add(a);
        self.h[1] = self.h[1].wrapping_add(b);
        self.h[2] = self.h[2].wrapping_add(c);
        self.h[3] = self.h[3].wrapping_add(d);
        self.h[4] = self.h[4].wrapping_add(e);
        self.h[5] = self.h[5].wrapping_add(f);
        self.h[6] = self.h[6].wrapping_add(g);
        self.h[7] = self.h[7].wrapping_add(h);
    }

    fn finalize_hex(mut self) -> String {
        let bit_len = self.total_len * 8;
        self.update(&[0x80]);
        while self.buf_len != 56 {
            self.update(&[0x00]);
        }
        self.update(&bit_len.to_be_bytes());
        let mut out = String::with_capacity(64);
        for word in self.h {
            out.push_str(&format!("{word:08x}"));
        }
        out
    }
}

fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut chunk = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        hasher.update(&chunk[..n]);
    }
    Ok(hasher.finalize_hex())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vector() {
        let mut h = Sha256::new();
        h.update(b"abc");
        assert_eq!(
            h.finalize_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
