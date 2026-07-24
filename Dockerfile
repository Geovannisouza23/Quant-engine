# syntax=docker/dockerfile:1

# --- Builder ---------------------------------------------------------------
# Debian-based (not Alpine/musl): the `ort` crate's `download-binaries`
# feature fetches prebuilt ONNX Runtime binaries that only cover glibc
# targets. Building also needs outbound HTTPS (protoc is vendored via
# `protoc-bin-vendored`, no network needed for that part, but the ONNX
# Runtime download and crates.io itself both require it).
FROM rust:1.96-slim-bookworm AS builder

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    pkg-config \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY rust-toolchain.toml ./
COPY Cargo.toml Cargo.lock build.rs ./
COPY proto ./proto
COPY migrations ./migrations
COPY src ./src
COPY benches ./benches

RUN cargo build --release \
    --bin quant-realtime \
    --bin quant-backtest-worker \
    --bin quant-feature-worker \
    --bin quant-optimizer-worker \
    --bin quant-engine

# --- Runtime -----------------------------------------------------------------
# glibc (not distroless/Alpine) for the same ONNX Runtime binary-
# compatibility reason as the builder stage.
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system quant \
    && useradd --system --gid quant --home-dir /app --shell /usr/sbin/nologin quant

WORKDIR /app

# `ort`'s `copy-dylibs` feature places `libonnxruntime*.so*` directly
# alongside the built binaries in `target/release/` — copying the whole
# directory's binaries + `.so*` files brings both over in one layer.
COPY --from=builder /app/target/release/quant-realtime /app/target/release/quant-backtest-worker \
    /app/target/release/quant-feature-worker /app/target/release/quant-optimizer-worker \
    /app/target/release/quant-engine /usr/local/bin/
COPY --from=builder /app/target/release/*.so* /usr/local/lib/

ENV LD_LIBRARY_PATH=/usr/local/lib
ENV APP_ENV=production
ENV QUANT_ENGINE_CONFIG_DIR=/app/config

RUN mkdir -p /app/data/model-registry /app/data/datasets /app/config \
    && chown -R quant:quant /app

USER quant

EXPOSE 50051 8081

HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=3 \
    CMD curl -fsS http://localhost:8081/health || exit 1

ENTRYPOINT ["quant-realtime"]
