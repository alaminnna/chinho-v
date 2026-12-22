<div align="center">
  <img src="static/logo.png" alt="Chinho logo" width="64" height="64" />
  <h1>Chinho (চিহ্ন) — Bengali &amp; Banglish AI Text Detector</h1>
  <p>
    Fast, lightweight, zero-bloat AI vs. Human text detection for <strong>Bengali &amp; Banglish</strong>.<br />
    Powered by <strong>Rust (Axum)</strong>, <strong>ONNX Runtime (INT8)</strong>, pure-Rust <strong>SentencePiece BPE</strong>, and <strong>28 length-debiased stylometric features</strong>.
  </p>

  <p>
    <a href="https://render.com/deploy?repo=https://github.com/alaminnna/chinho-v">
      <img src="https://render.com/images/deploy-to-render-button.svg" alt="Deploy to Render" height="36" />
    </a>
  </p>

  <p>
    <img src="https://img.shields.io/badge/Rust-Axum%200.8-0A0A0A?style=flat-square&logo=rust" alt="Rust Axum" />
    <img src="https://img.shields.io/badge/ONNX%20Runtime-INT8%20Quantized-0A0A0A?style=flat-square&logo=onnx" alt="ONNX INT8" />
    <img src="https://img.shields.io/badge/Models-v4%20%7C%20v3%20Flash%20%7C%20v2-D71921?style=flat-square" alt="Tri-model" />
    <img src="https://img.shields.io/badge/Render-Free%20Tier%20Ready-0A0A0A?style=flat-square&logo=render" alt="Render Free Tier" />
  </p>
</div>

---

## One-Click Deploy on Render

Click **Deploy to Render** above — the included [`render.yaml`](render.yaml) Blueprint and multi-stage [`Dockerfile`](Dockerfile) automatically build the release Rust binary, bundle the INT8 ONNX models (`v4`, `v3 Flash`, `v2`), configure `/health` checks, and run within the **512 MB RAM Free Tier**.

---

## UI Showcase

Minimal, high-contrast **Nothing OS-inspired** interface with dark/light mode, directional page transitions, desktop top header (`Home · Detect · Benchmarks · Models · API`), and mobile bottom floating pill dock.

| Landing Page (`/`) | Detector (`/detect`) |
| :---: | :---: |
| ![Chinho Landing Page](docs/screenshots/home.png) | ![Chinho Detector](docs/screenshots/detect.png) |

| Benchmarks & Color-Coded Top-3 Graph (`/benchmarks`) | Model Downloads (`/models`) |
| :---: | :---: |
| ![Chinho Benchmarks](docs/screenshots/benchmarks.png) | ![Chinho Model Downloads](docs/screenshots/models.png) |

<details>
<summary><strong>API Documentation &amp; Live Tester (`/api`)</strong></summary>
<br />
<p align="center">
  <img src="docs/screenshots/api.png" alt="Chinho API Docs" width="100%" />
</p>
</details>

---

## Included INT8 Models (Hot-Loaded at Startup)

All three models are kept in `Arc<AppState>` with zero reload overhead when switching models per request:

| Model Key | Label | ONNX Size | Compressed Bundle | Role |
| :--- | :--- | ---: | ---: | :--- |
| **`v4`** *(default)* | Chinho v4 (INT8 ONNX) | **6.79 MB** | `chinho_v4_release.zip` (6.01 MB) | Recommended · lowest Human & Poetry FPR |
| **`v3`** / `v3-flash` | Chinho v3 Flash (INT8 ONNX) | **4.20 MB** | `chinho_v3_release.zip` (3.77 MB) | Ultra-lite & fastest CPU inference |
| **`v2`** | Chinho v2 (INT8 ONNX) | **7.27 MB** | `chinho_v2_release.zip` (6.43 MB) | Balanced Banglish & literature fallback |

- **Strict preprocessing parity:** Unicode NFC normalization + alternative Bengali danda `৷` (U+09F7) → `।` (U+0964) executed **once** per request and shared across stylometry and tokenization.
- **28 length-debiased stylometric features:** Burstiness (`cv`, `log_var`), lexical diversity (`TTR`, `root_ttr`, `hapax`), punctuation ratios, unigram/bigram entropy, and Bengali/Latin/Digit script ratios, standardized and clamped to `[-6.0, 6.0]`.
- **Dynamic threshold guardrail:** `v4` applies `0.50` on standard texts (`≥ 80` words) and `0.65` on short inputs (`< 80` words) with a Bengali confidence warning banner.

---

## Verified Benchmarks

### 1. Official In-Domain Bengali Test Set (`n = 12,000` rows: 6,000 Human / 6,000 AI)
- **Chinho v2:** Accuracy `88.63%` · Macro F1 `0.8863` · Long-text Human FPR `4.92%` · Poetry FPR `11.44%`
- **Chinho v4:** Full-length test F1 `0.8860` · Human FPR `8.47%`

### 2. Chinho Hard 120-Sample Head-to-Head Benchmark
Short BN Human (25), Banglish Human (20), Poetry Human (15), AI BN (30), AI Banglish (30). Raw results saved in [`chinho_full_benchmark.json`](chinho_full_benchmark.json).

Composite formula: `0.35 * F1 + 0.30 * (100 - Human_FPR) + 0.20 * Banglish_F1 + 0.10 * (100 - Poetry_FPR) + 0.05 * clamp(100 - Latency_ms, 0, 100)`

| Rank | Model | Device | Overall ↑ | F1 ↑ | Human Err ↓ | Banglish F1 ↑ | Poetry Err ↓ | Latency ↓ |
| ---: | :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| **#1** | BanglaBERT *(zero-shot)* | CUDA (`110.6M`) | **31.4** | 39.5% | 91.7% | 50.4% | 93.3% | 14.3 ms |
| **#2** | **Chinho v4** *(INT8 ONNX)* | CPU (`6.79 MB`) | **29.9** | 25.6% | **68.3%** | 12.0% | **46.7%** | 25.6 ms |
| **#3** | **Chinho v2** *(INT8 ONNX)* | CPU (`7.27 MB`) | **26.9** | 29.3% | 80.0% | 13.1% | 53.3% | 31.9 ms |
| **#4** | XLM-RoBERTa-base *(zero-shot)* | CUDA (`278.0M`) | **23.7** | 33.3% | 100.0% | 37.5% | 100.0% | 8.8 ms |
| **#5** | mBERT *(zero-shot)* | CUDA (`177.9M`) | **23.7** | 33.3% | 100.0% | 37.5% | 100.0% | 9.3 ms |
| **#6** | **Chinho v3 Flash** *(INT8 ONNX)* | CPU (`4.20 MB`) | **21.4** | 23.7% | 83.3% | 6.0% | 73.3% | **15.4 ms** |

> Base BERT models are untrained zero-shot baselines (`XLM-R` and `mBERT` flag 100% of human texts as AI). **Chinho v4** achieves the lowest Human FPR (`68.3%`) and Poetry FPR (`46.7%`) while running on CPU in just **6.79 MB**.

### 3. Rust CPU Inference Optimizations (50-Run Local Release Benchmark)
- `GraphOptimizationLevel::Level3`, `with_memory_pattern(true)`, `with_parallel_execution(false)`, `inter_threads=1`, `intra_threads=4`
- Zero-copy `TensorRef::from_array_view` over pre-allocated buffers (removed all per-request `.clone()` allocations)
- Single-pass Unicode NFC normalization + zero-allocation `encode_normalized_into`
- 4 dummy warmup inferences per model at startup

| Model | Threads | Before Mean | After Mean | Before p50 | After p50 | After min | Speedup |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **Chinho v4** | 4 | 53.42 ms | **41.71 ms** | 53.16 ms | **37.69 ms** | 33.44 ms | **-21.9% mean / -29.1% p50** |
| **Chinho v3 Flash** | 4 | — | **24.34 ms** | — | **24.16 ms** | 22.84 ms | — |
| **Chinho v2** | 4 | — | **58.55 ms** | — | **58.05 ms** | 55.96 ms | — |

---

## REST API

| Method | Route | Description |
| :--- | :--- | :--- |
| `POST` | `/api/detect` | Run AI/Human detection (`{"text": "...", "model": "v4" \| "v3" \| "v2"}`) |
| `GET` | `/api/model-info` | Metadata, byte sizes, and startup SHA-256 hashes for all bundles & artifacts |
| `GET` | `/download/bundle-v4` | Download `chinho_v4_release.zip` (6.01 MB) |
| `GET` | `/download/bundle-v3` | Download `chinho_v3_release.zip` (3.77 MB) |
| `GET` | `/download/bundle` | Download `chinho_v2_release.zip` (6.43 MB) |
| `GET` | `/download/{artifact}` | Allowlisted file download (`model_int8.onnx`, `scaler.json`, `tokenizer.model`, `tokenizer.vocab`) |
| `GET` | `/health` | Health check endpoint (used by Render & Docker) |
| `GET` | `/api/stats` | In-memory server counters (no user text is ever stored) |

```bash
curl -X POST http://localhost:8080/api/detect \
  -H "Content-Type: application/json" \
  -d '{"text":"গতকাল বিকেলে মিরপুর থেকে ফেরার পথে যে কী অবস্থা হয়েছিল, তা আর বলার মতো না।","model":"v4"}'
```

---

## Run Locally

```bash
git clone https://github.com/alaminnna/chinho-v.git
cd chinho-v
cargo build --release
CHINHO_ORT_THREADS=4 PORT=8080 ./target/release/chinho
```

Open `http://localhost:8080` on PC or `http://<YOUR_LAN_IP>:8080` on your phone.

### Environment Variables

| Variable | Default | Purpose |
| :--- | :--- | :--- |
| `HOST` | `0.0.0.0` | Bind address |
| `PORT` | `8080` | HTTP port |
| `CHINHO_THRESHOLD` | `0.65` | Base AI decision threshold (`v4` uses `0.50` for `≥80` words, `0.65` for `<80` words) |
| `CHINHO_ORT_THREADS` | `4` (`1` on Render) | ONNX Runtime intra-op CPU threads |
| `CHINHO_MAX_CONCURRENCY` | `4` (`2` on Render) | Semaphore limit for concurrent inferences |
| `CHINHO_RATE_LIMIT_MAX` | `30` | Max `/api/detect` requests per IP per window |
| `CHINHO_RATE_LIMIT_WINDOW_SECS` | `60` | Rate limit window in seconds |

---

## Project Structure

```text
chinho-v/
├── src/
│   ├── main.rs         # Axum server, routes, compression, CORS, graceful shutdown
│   ├── config.rs       # Env-driven configuration
│   ├── features.rs     # 28 Bengali stylometric features + NFC/danda normalization + scaler
│   ├── tokenizer.rs    # Pure-Rust cached SentencePiece BPE tokenizer (zero-alloc hot path)
│   ├── inference.rs    # Tri-model ONNX Runtime engine (TensorRef zero-copy + startup warmup)
│   ├── downloads.rs    # Streaming model download handlers + pure-Rust SHA-256
│   ├── api.rs          # /api/detect, /health, /api/stats handlers
│   └── middleware.rs   # Per-IP rate limiter & security headers
├── static/             # Nothing OS monochrome multi-page SPA (dark/light theme)
├── models/             # INT8 ONNX models (v4, v3 Flash, v2) + release zips + tokenizers
├── data/               # Verified benchmark JSON used by /benchmarks
├── docs/screenshots/   # UI screenshots embedded in this README
├── chinho_full_benchmark.json
├── Dockerfile          # Multi-stage Debian slim container (512 MB RAM safe)
└── render.yaml         # One-Click Render Blueprint
```

---

## License

MIT — built by [alaminnna](https://github.com/alaminnna). Training pipeline repository: [Chinho](https://github.com/alaminnna/Chinho).
