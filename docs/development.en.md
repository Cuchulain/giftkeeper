[Česky](development.md) · **English**

# Development

## Requirements

- Rust (stable, edition 2024; verified with 1.100), `cargo`.
- Node 26 (LTS) and pnpm 12 (`corepack` is no longer shipped with Node 25+: `npm i -g pnpm`).
- Docker with Compose for building the image and the smoke test.
- Optionally `shellcheck`, `actionlint`, `hadolint` for scripts, workflows and the Dockerfile.

## Running in development

Two terminal windows:

```sh
# 1) backend on 127.0.0.1:8080 with a local database in the ./data folder (ignored by git)
cd backend
GIFTKEEPER_DATA_DIR=../data GIFTKEEPER_BIND=127.0.0.1:8080 GIFTKEEPER_COOKIE_SECURE=false cargo run

# 2) frontend (Vite, port 5173, /api is proxied to 127.0.0.1:8080)
cd frontend
pnpm install
pnpm dev
```

Open <http://localhost:5173>. The `Secure` cookie is turned off in development because it runs over HTTP.
The default `GIFTKEEPER_DATA_DIR` is `/data`, so always override it in development. All variables are in `.env.example`.

You create the first account in the application the same way as in production. Test data is never inserted
into the production database automatically (seeding belongs only in tests or in an explicit development script).

## Tests and checks

```sh
# backend
cd backend && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test

# frontend
cd frontend && pnpm install && pnpm check && pnpm test && pnpm build

# e2e (Playwright against a running server with a fresh database)
cd frontend && pnpm exec playwright install chromium   # once
E2E_BASE_URL=http://127.0.0.1:8080 pnpm e2e

# Docker
docker compose up -d --build   # http://localhost:8787
scripts/smoke-test.sh          # separate instance, its own volume and port
```

The e2e tests create the first administrator, so they need an empty database. The procedure is the same as in CI:
build the frontend (`pnpm build`), run the binary with a temporary directory
(`GIFTKEEPER_DATA_DIR=$(mktemp -d) GIFTKEEPER_STATIC_DIR=frontend/dist GIFTKEEPER_COOKIE_SECURE=false
GIFTKEEPER_BIND=127.0.0.1:8080 backend/target/release/giftkeeper`) and then run `pnpm e2e`.
The tests run in two Playwright projects: desktop and mobile (Pixel 7).

## Repository structure

```
backend/         Rust crate `giftkeeper` (binary and library), migrations/, tests/
frontend/        Vite + Svelte 5 + TypeScript + Tailwind CSS 4 (src/, e2e/)
scripts/         backup.sh, restore.sh, smoke-test.sh
docs/            documentation (api.md and architecture.md are the contract)
Dockerfile       node (frontend) → rust (backend) → distroless
compose.yaml     local run (OrbStack), port 8787
compose.portainer.yaml   production stack from the image in GHCR
.github/workflows/       ci.yml (tests), docker.yml (multi-arch image to GHCR)
```

Module details: [architecture.en.md](architecture.en.md). The binary's command-line commands:
`serve` (default), `backup --output <file>`, `restore <file>`, `healthcheck`, `set-password <user>`.

## Image and CI

- The `Dockerfile` is multi-stage; for Rust dependencies an empty project with the manifests is compiled first, so changing
  sources does not recompile the dependencies. `backend/Cargo.toml` therefore must have `src/lib.rs` and `src/main.rs` in their default places,
  and `backend/Cargo.lock` must be in git (the build runs with `--locked`; likewise the frontend with `pnpm install --frozen-lockfile`).
- The `pnpm` and Node versions for the image are in `ARG`s in the Dockerfile (`PNPM_VERSION`, `NODE_VERSION`) and in `env` in `.github/workflows/ci.yml`;
  change them together.
- `ci.yml` runs on pushes to `main` and on pull requests: backend (fmt, clippy, test), frontend (check, test, build),
  e2e against the release binary. `docker.yml` builds the image natively for amd64 and arm64, only builds in PRs, publishes `edge` on `main`,
  and on a `vX.Y.Z` tag publishes versioned tags and `latest` to `ghcr.io/<owner>/giftkeeper`.
- Release: update `CHANGELOG.md` and the version in `backend/Cargo.toml` and `frontend/package.json`, create the tag `vX.Y.Z`.

## Conventions (from AGENTS.md)

- Code, identifiers, comments and commit messages in English; user and operations documentation in Czech and English
  (the English version lives in a sibling `*.en.md` file, keep both in sync; `api.md` is English only).
- UI: Czech is the default, English second; all texts go through i18n keys.
- **Privacy**: gift visibility is computed only through `backend/src/privacy.rs`. Every new endpoint with gift data
  needs a test that the recipient does not see a hidden gift even indirectly (counts, totals, photos, history, export, sync).
- **Money**: `i64` hellers on the backend, integers (`Number.isSafeInteger`) in the frontend; no floats;
  the input "129,50" is converted to 12950 by string processing.
- **SQL**: parameterized queries only; dynamic columns only from a whitelist. SQLx is used with runtime-checked queries
  (`query`, `query_as`), without the `query!` macros, so the build does not need a database.
- Migrations: existing ones are never changed, only new ones are added (`backend/migrations/`).
- No default password, telemetry, external CDN, fonts or scripts (the CSP is strict).
- No placeholders or non-functional buttons; anything that cannot be finished belongs in `TASKS.md` with the reason.
- An API change = edit `docs/api.md` first.
