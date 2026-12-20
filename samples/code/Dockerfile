# syntax=docker/dockerfile:1.7
# escape=\
#
# Dockerfile for Glasswing, a fictional Rust web service with a Node-built
# front end. Exercises: parser directives, multi-stage builds, ARG before
# FROM, BuildKit cache and secret mounts, heredocs in RUN and COPY, JSON and
# shell forms, line continuations, ONBUILD, HEALTHCHECK, and variable
# substitution with defaults (${VAR:-x}, ${VAR:+y}).

ARG RUST_VERSION=1.83
ARG NODE_VERSION=22
ARG DEBIAN_RELEASE=bookworm
ARG APP_USER=glasswing

# ---------------------------------------------------------------------------
# Stage 1: front end
# ---------------------------------------------------------------------------
FROM --platform=$BUILDPLATFORM node:${NODE_VERSION}-${DEBIAN_RELEASE}-slim AS web
WORKDIR /src/web
ENV NODE_ENV=production \
    npm_config_fund=false \
    npm_config_update_notifier=false

COPY web/package.json web/package-lock.json ./
RUN --mount=type=cache,target=/root/.npm \
    npm ci --include=dev

COPY web/ ./
RUN npm run build && \
    find dist -name '*.map' -delete && \
    du -sh dist

# ---------------------------------------------------------------------------
# Stage 2: chef, to cache dependencies apart from sources
# ---------------------------------------------------------------------------
FROM rust:${RUST_VERSION}-slim-${DEBIAN_RELEASE} AS chef
RUN cargo install --locked cargo-chef@0.1.68
WORKDIR /src

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# ---------------------------------------------------------------------------
# Stage 3: build
# ---------------------------------------------------------------------------
FROM chef AS build
ARG TARGETARCH
ARG CARGO_PROFILE=release
ARG FEATURES=""

RUN apt-get update \
 && apt-get install --no-install-recommends -y \
        pkg-config \
        libssl-dev \
        libsqlite3-dev \
        protobuf-compiler \
 && rm -rf /var/lib/apt/lists/*

COPY --from=planner /src/recipe.json recipe.json
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/src/target,id=target-${TARGETARCH} \
    cargo chef cook --profile ${CARGO_PROFILE} --recipe-path recipe.json

COPY . .
COPY --from=web /src/web/dist ./static

# A private registry token, never stored in a layer.
RUN --mount=type=secret,id=cargo_token,env=CARGO_REGISTRIES_INTERNAL_TOKEN \
    --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/src/target,id=target-${TARGETARCH} \
    cargo build --locked --profile ${CARGO_PROFILE} ${FEATURES:+--features "$FEATURES"} \
 && mkdir -p /out \
 && cp target/${CARGO_PROFILE}/glasswing /out/ \
 && strip /out/glasswing

# A heredoc RUN: the whole script runs in one shell.
RUN <<EOF
set -eu
/out/glasswing --version
echo "Built for ${TARGETARCH:-unknown} with profile ${CARGO_PROFILE}"
# Smoke test a config with CJK, emoji and a right-to-left name.
cat > /tmp/smoke.toml <<'TOML'
[site]
title = "玻璃翼 · ガラスの翼 · 유리 날개 🦋"
footer = "جناح زجاجي"
TOML
/out/glasswing check --config /tmp/smoke.toml
EOF

# ---------------------------------------------------------------------------
# Stage 4: runtime
# ---------------------------------------------------------------------------
FROM debian:${DEBIAN_RELEASE}-slim AS runtime
ARG APP_USER
ARG VERSION=0.0.0-dev
ARG GIT_SHA

LABEL org.opencontainers.image.title="Glasswing" \
      org.opencontainers.image.description="A small publishing server" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${GIT_SHA:-unknown}" \
      org.opencontainers.image.licenses="MIT"

RUN apt-get update \
 && apt-get install --no-install-recommends -y ca-certificates libsqlite3-0 tini curl \
 && rm -rf /var/lib/apt/lists/* \
 && groupadd --system --gid 10001 "${APP_USER}" \
 && useradd --system --uid 10001 --gid "${APP_USER}" --home-dir /var/lib/glasswing --create-home "${APP_USER}"

# COPY with a heredoc writes a file without a build context.
COPY --chmod=0644 <<"CONF" /etc/glasswing/glasswing.toml
# Default settings; mount your own over this file.
[server]
listen = "0.0.0.0:8080"
workers = 0            # 0 means one per CPU

[storage]
path = "/var/lib/glasswing/data.sqlite3"

[i18n]
default = "en"
available = ["en", "zh-Hans", "zh-Hant", "ja", "ko", "fr", "de", "es"]
CONF

COPY --from=build --chown=10001:10001 /out/glasswing /usr/local/bin/glasswing

ENV RUST_LOG=info,glasswing=debug \
    GLASSWING_CONFIG=/etc/glasswing/glasswing.toml \
    TZ=UTC

USER ${APP_USER}
WORKDIR /var/lib/glasswing
VOLUME ["/var/lib/glasswing"]
EXPOSE 8080/tcp

HEALTHCHECK --interval=30s --timeout=3s --start-period=10s --retries=3 \
    CMD curl --fail --silent --show-error http://127.0.0.1:8080/healthz || exit 1

STOPSIGNAL SIGTERM
ENTRYPOINT ["/usr/bin/tini", "--", "/usr/local/bin/glasswing"]
CMD ["serve", "--config", "/etc/glasswing/glasswing.toml"]

# ---------------------------------------------------------------------------
# Stage 5: a base image for plugins built on top of Glasswing
# ---------------------------------------------------------------------------
FROM runtime AS plugin-base
USER root
ONBUILD COPY plugins/ /usr/local/lib/glasswing/plugins/
ONBUILD RUN glasswing plugins verify /usr/local/lib/glasswing/plugins
USER ${APP_USER}

# Shell form with an explicit shell, for the debug image only.
FROM runtime AS debug
USER root
SHELL ["/bin/bash", "-o", "pipefail", "-c"]
RUN apt-get update && apt-get install --no-install-recommends -y sqlite3 strace jq \
 && rm -rf /var/lib/apt/lists/* \
 && echo 'alias ll="ls -la --color=auto"' >> /etc/bash.bashrc
USER ${APP_USER}
CMD ["serve", "--config", "/etc/glasswing/glasswing.toml", "--log-format", "pretty"]
