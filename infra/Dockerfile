# =============================================================================
# Qelya v0.7.0 — Production Multi-Stage Dockerfile
# Stage 1: Node 22 Vite/React SPA Build (apps/liquid-os-web)
# Stage 2: Rust Release Build (liquid-gateway HTTP/WS/SSE + QUIC/LCBP + LLM)
# Stage 3: Hardened Minimal Debian Slim Runtime (:8080 TCP + :8443 UDP)
# =============================================================================

# -----------------------------------------------------------------------------
# Stage 1: Frontend Web OS Build (Node 22)
# -----------------------------------------------------------------------------
FROM node:22-bookworm-slim AS web-builder

WORKDIR /build/apps/liquid-os-web

COPY apps/liquid-os-web/package.json apps/liquid-os-web/package-lock.json* ./
RUN if [ -f package-lock.json ]; then npm ci --no-audit --no-fund; else npm install --no-audit --no-fund; fi

COPY apps/liquid-os-web/ ./
RUN npm run build

# -----------------------------------------------------------------------------
# Stage 2: Rust Gateway Release Build
# -----------------------------------------------------------------------------
FROM rust:1-bookworm AS rust-builder

WORKDIR /build

RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    cmake \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock ./
COPY crates/ ./crates/

RUN cargo build --release --locked --bin liquid-gateway

# -----------------------------------------------------------------------------
# Stage 3: Minimal Hardened Production Runtime
# -----------------------------------------------------------------------------
FROM debian:bookworm-slim AS runtime

LABEL org.opencontainers.image.title="Qelya Edge Gateway" \
      org.opencontainers.image.description="Qelya v0.7.0 Zero-Chrome Pure Intent OS — Dual-Stack HTTP/WS/SSE + QUIC/LCBP v0.1 Edge Gateway & Flagship Web OS" \
      org.opencontainers.image.version="0.7.0" \
      org.opencontainers.image.vendor="Qelya" \
      org.opencontainers.image.source="https://github.com/hakille/qelya"

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    tini \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 qelya \
    && useradd --uid 10001 --gid 10001 --shell /usr/sbin/nologin --create-home qelya

WORKDIR /app

COPY --from=rust-builder --chown=qelya:qelya /build/target/release/liquid-gateway /usr/local/bin/liquid-gateway
COPY --from=web-builder --chown=qelya:qelya /build/apps/liquid-os-web/dist /app/static

ENV LIQUID_BIND_HOST=0.0.0.0 \
    LIQUID_HTTP_PORT=8080 \
    LIQUID_QUIC_PORT=8443 \
    LIQUID_STATIC_DIR=/app/static \
    LIQUID_DATA_REGION=eu-west-paris \
    RUST_LOG=liquid_gateway=info,tower_http=info

EXPOSE 8080/tcp
EXPOSE 8443/udp

USER qelya:qelya

HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/api/v1/health || exit 1

ENTRYPOINT ["/usr/bin/tini", "--"]
CMD ["/usr/local/bin/liquid-gateway"]
