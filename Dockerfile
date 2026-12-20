# syntax=docker/dockerfile:1

# GiftKeeper image: Node (frontend build) -> Rust (backend build) -> distroless (runtime).
# Builds natively on linux/amd64 and linux/arm64 (no cross compilation, no QEMU needed).
#
#   docker build -t giftkeeper:local .

ARG NODE_VERSION=26
ARG PNPM_VERSION=12.29.0
ARG COREPACK_VERSION=0.37.0
ARG RUST_VERSION=1
ARG DEBIAN_RELEASE=trixie

# ---------------------------------------------------------------------------
# 1) Frontend: Vite + Svelte -> /build/frontend/dist
# ---------------------------------------------------------------------------
FROM node:${NODE_VERSION}-${DEBIAN_RELEASE}-slim AS frontend
ARG PNPM_VERSION
ARG COREPACK_VERSION
# Node >= 25 no longer bundles corepack, so install it first.
RUN npm install --global --no-fund --no-audit "corepack@${COREPACK_VERSION}" \
 && corepack enable \
 && corepack prepare "pnpm@${PNPM_VERSION}" --activate
ENV CI=true
WORKDIR /build/frontend

# Dependency layer: only manifests, so source edits do not invalidate it.
COPY frontend/package.json frontend/pnpm-lock.yaml frontend/pnpm-workspace.yaml* frontend/.npmrc* ./
RUN --mount=type=cache,target=/root/.local/share/pnpm/store \
    pnpm install --frozen-lockfile

COPY frontend/ ./
RUN pnpm build

# ---------------------------------------------------------------------------
# 2) Backend: Rust release binary (SQLite is bundled, no system libraries)
# ---------------------------------------------------------------------------
FROM rust:${RUST_VERSION}-slim-${DEBIAN_RELEASE} AS backend
WORKDIR /build/backend

# Dependency layer: compile all dependencies against a stub crate first.
COPY backend/Cargo.toml backend/Cargo.lock ./
RUN mkdir src \
 && echo 'fn main() {}' > src/main.rs \
 && : > src/lib.rs
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=locked \
    cargo build --release --locked

# Real sources (migrations/ is embedded at compile time by sqlx::migrate!).
# Touch the crate roots so cargo does not reuse the stub build because of old mtimes.
COPY backend/ ./
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=locked \
    touch src/main.rs src/lib.rs \
 && cargo build --release --locked \
 && strip target/release/giftkeeper \
 && mkdir -p /out/data \
 && cp target/release/giftkeeper /out/giftkeeper

# ---------------------------------------------------------------------------
# 3) Runtime: distroless, non-root (65532), no shell
# ---------------------------------------------------------------------------
FROM gcr.io/distroless/cc-debian13:nonroot AS runtime

ARG VERSION=dev
ARG REVISION=unknown
ARG SOURCE_URL=""

LABEL org.opencontainers.image.title="GiftKeeper" \
      org.opencontainers.image.description="Self-hosted family gift tracker (private gift planning for Yule, Christmas, birthdays)" \
      org.opencontainers.image.licenses="AGPL-3.0-or-later" \
      org.opencontainers.image.source="${SOURCE_URL}" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${REVISION}"

COPY --from=backend  --chown=65532:65532 /out/giftkeeper /app/giftkeeper
COPY --from=frontend --chown=65532:65532 /build/frontend/dist /app/static
# /data is created owned by 65532 so that a fresh named volume inherits the ownership.
COPY --from=backend  --chown=65532:65532 /out/data /data

ENV GIFTKEEPER_DATA_DIR=/data \
    GIFTKEEPER_STATIC_DIR=/app/static \
    GIFTKEEPER_BIND=0.0.0.0:8080

USER 65532:65532
WORKDIR /app
VOLUME ["/data"]
EXPOSE 8080
STOPSIGNAL SIGTERM

HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
    CMD ["/app/giftkeeper", "healthcheck"]

ENTRYPOINT ["/app/giftkeeper"]
CMD ["serve"]
