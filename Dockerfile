# syntax=docker/dockerfile:1

# =============================================================================
# Stage 1: Build the Yanluo Rust CLI binary
# =============================================================================
FROM rust:1-bookworm AS builder

WORKDIR /src

# Copy workspace manifests and crate sources
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN cargo build --release --locked --bin yanluo \
    && strip /src/target/release/yanluo

# =============================================================================
# Stage 2: Minimal Linux CI runtime (Node.js + Yanluo runtimes + Playwright)
# =============================================================================
FROM node:24-bookworm-slim AS runtime

ARG PLAYWRIGHT_BROWSERS="chromium"

LABEL org.opencontainers.image.title="Yanluo Verification Engine (CI)" \
      org.opencontainers.image.description="Multi-layer verification engine with Rust CLI, Code-UI sandbox, HTTP driver, and Playwright browser E2E runtime" \
      org.opencontainers.image.source="https://github.com/dev-creations/yanluo.io" \
      org.opencontainers.image.licenses="MIT"

ENV YANLUO_RUNTIME_DIR=/opt/yanluo/runtimes/code-ui-driver \
    PLAYWRIGHT_BROWSERS_PATH=/ms-playwright \
    npm_config_update_notifier=false \
    npm_config_fund=false

# Install minimal runtime utilities:
# - ca-certificates + curl: required for HTTPS @http contract verification
# - git: required for branch/commit metadata in .yanluo/history.sqlite
# - tini: reaps zombie browser child processes cleanly in CI containers
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        git \
        tini \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /opt/yanluo

# Install runtime dependencies first for better Docker layer caching
COPY runtimes/code-ui-driver/package.json runtimes/code-ui-driver/package-lock.json ./runtimes/code-ui-driver/
COPY runtimes/browser-driver/package.json runtimes/browser-driver/package-lock.json ./runtimes/browser-driver/

RUN npm --prefix /opt/yanluo/runtimes/code-ui-driver ci --omit=dev \
    && npm --prefix /opt/yanluo/runtimes/browser-driver ci --omit=dev \
    && /opt/yanluo/runtimes/browser-driver/node_modules/.bin/playwright-core install --with-deps ${PLAYWRIGHT_BROWSERS} \
    && rm -rf /var/lib/apt/lists/* /root/.npm

# Copy runtime driver sources and compiled Yanluo CLI binary
COPY runtimes/code-ui-driver ./runtimes/code-ui-driver
COPY runtimes/browser-driver ./runtimes/browser-driver
COPY runtimes/trace-sdk ./runtimes/trace-sdk
COPY --from=builder /src/target/release/yanluo /usr/local/bin/yanluo

# Ensure non-root CI users (`docker run --user uid:gid`) can read/execute runtimes and browsers
RUN chmod -R a+rX /opt/yanluo /ms-playwright \
    && mkdir -p /workspace \
    && chmod 1777 /workspace \
    && yanluo --version

WORKDIR /workspace

ENTRYPOINT ["/usr/bin/tini", "--", "yanluo"]
CMD ["--help"]
