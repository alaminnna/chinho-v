# syntax=docker/dockerfile:1

# ── Stage 1: Build release binary ──────────────────────────────────────────────
FROM rust:1.85-bookworm AS builder

WORKDIR /app

# Build dependencies first for optimal Docker layer caching
COPY Cargo.toml Cargo.lock* ./
RUN mkdir -p src && echo "fn main() {}" > src/main.rs && \
    cargo build --release --locked || cargo build --release
RUN rm -rf src

# Build the actual Chinho binary and stage optional shared libraries
COPY src ./src
RUN touch src/main.rs && cargo build --release && \
    mkdir -p /out/lib && \
    (cp -a target/release/libonnxruntime* /out/lib/ 2>/dev/null || true)

# ── Stage 2: Minimal runtime image (Render Free Tier: 512 MB RAM) ─────────────
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates \
        libstdc++6 \
        libgomp1 \
        curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -m -u 10001 chinho

WORKDIR /app

# Copy binary and any bundled ONNX Runtime shared libraries produced by `copy-dylibs`
COPY --from=builder /app/target/release/chinho /usr/local/bin/chinho
COPY --from=builder /out/lib/ /usr/local/lib/
RUN ldconfig

# Copy model artifacts, benchmark data, and static frontend
COPY models ./models
COPY data ./data
COPY static ./static

RUN chown -R chinho:chinho /app
USER chinho

ENV HOST=0.0.0.0 \
    PORT=8080 \
    CHINHO_MODELS_DIR=/app/models \
    CHINHO_STATIC_DIR=/app/static \
    CHINHO_ORT_THREADS=1 \
    CHINHO_MAX_CONCURRENCY=2 \
    RUST_LOG=chinho=info,tower_http=info

EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD curl -fsS http://127.0.0.1:${PORT}/health || exit 1

ENTRYPOINT ["/usr/local/bin/chinho"]
