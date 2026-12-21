[Česky](architecture.md) · **English**

# GiftKeeper Architecture

GiftKeeper is a single self-hosted application: a Rust server (Axum) serves both the REST API and the built
frontend (Svelte 5 SPA/PWA) and stores data in SQLite (WAL) in the persistent `/data` directory.
No external services, CDNs or telemetry.

```mermaid
flowchart LR
  subgraph Klient[Browser / PWA]
    UI[Svelte 5 UI] --> Store[IndexedDB<br/>per account]
    UI --> Queue[Operation queue]
    SW[Service Worker<br/>app shell cache]
  end
  Queue -- POST /api/sync/push --> API
  Store -- GET /api/sync/pull --> API
  UI -- REST /api/* --> API
  subgraph Kontejner[giftkeeper :8080, non-root, read-only rootfs]
    API[Axum router] --> Priv[privacy.rs<br/>visible gifts]
    API --> Static[/app/static/]
    Priv --> DB[(SQLite WAL<br/>/data/giftkeeper.db)]
    API --> Photos[/data/photos/]
  end
  Proxy[Reverse proxy HTTPS] --> API
```

## Repository structure

```
backend/            Rust crate `giftkeeper` (binary and library for integration tests)
  migrations/       SQLx migrations (embedded in the binary, run automatically at startup)
  src/
    main.rs         CLI: serve (default) | backup | restore
    lib.rs          build_app(state) -> Router (also used by tests)
    config.rs       configuration from GIFTKEEPER_* env variables
    db.rs           pool (WAL, foreign_keys, busy_timeout), migrations, change seq
    error.rs        AppError -> JSON errors per docs/api.md
    auth/           argon2id, sessions, CSRF, rate limit, CurrentUser extractor
    privacy.rs      THE ONLY source of the gift visibility rule (SQL fragment)
    money.rs        financial calculations in hellers (i64), allocation of shared gifts
    entities/       definitions of synchronized entities, validation, CRUD, merge
    api/            HTTP handlers (auth, users, settings, entities, gifts, events,
                    dashboard, overview, stats, budgets, photos, sync, export, admin)
    photos.rs       image decoding/normalization (EXIF removal)
    backup.rs       VACUUM INTO snapshot + tar.gz, staged restore
    solstice.rs     winter solstice date calculation (Meeus) for the Yule template
  tests/            integration tests (Router + tower::ServiceExt::oneshot, temporary DB)
frontend/           Vite + Svelte 5 + TypeScript strict + Tailwind CSS 4 + Lucide
  src/lib/          api client, IndexedDB, sync engine, finance.ts, i18n, router, formats
  src/routes/       screens
  src/components/   UI components
  e2e/              Playwright tests
scripts/            backup.sh (cron on the host), restore.sh, smoke-test.sh
docs/               documentation
Dockerfile          multi-stage (node build → rust build → distroless/debian-slim runtime)
compose.yaml        local development/testing (OrbStack), port 8787 → 8080
compose.portainer.yaml  production, prebuilt image from GHCR, external proxy network
```

## Backend

- **Axum 0.8 + Tokio**, `tower-http` (compression, trace, body limits, static files with fallback to `index.html`, security headers).
- **SQLx 0.9 + SQLite**: `journal_mode=WAL`, `synchronous=NORMAL`, `foreign_keys=ON`, `busy_timeout=5s`. Migrations via `sqlx::migrate!()` at startup. Queries are strictly parameterized; dynamic parts of SQL (column names for PATCH, ordering) come only from whitelists in the code.
- **Change sequence**: every change to a synchronized entity runs `UPDATE change_counter SET seq = seq + 1 RETURNING seq` in the same transaction and stores `seq` on the record. Pull returns records with `seq > since`.
- **Entity engine**: every synchronized entity has a field description (type, validation, who may write). The same logic serves both REST CRUD and sync push (create/update/delete, three-way field-level merge).
- **Privacy**: `privacy.rs` provides the SQL fragment "gifts visible to user X" (CTE). Every query that works with gifts (lists, search, dashboard, overviews, statistics, budgets, photos, history, exports, sync) must use it. Permission tests cover every endpoint.
- **Graceful shutdown**: SIGTERM/SIGINT → `axum::serve(...).with_graceful_shutdown`, then `pool.close()` (WAL checkpoint).
- **Logging**: `tracing` (JSON or text), without passwords, tokens, cookies, note contents or gift names.

## Frontend

- **Svelte 5 (runes)**, a custom lightweight router on the History API (no SvelteKit – the server serves static files and `index.html` for unknown paths).
- **Data**: IndexedDB (the `idb` library) – the `giftkeeper-<userId>` database with a store for each entity, `outbox` (operation queue), `meta` (cursor, last sync), `cache` (latest read-model responses for offline). The reactive layer `src/lib/data.svelte.ts` holds entities in `$state` and writes through `mutate()`.
- **Writes** always go through the outbox: local application of the change (optimistic) → an operation with `op_id`, `base_version`, `base`, `changes` → pushed immediately if online. Unsent changes are never silently overwritten: pull does not overwrite a local record with a pending operation; a conflict from push is shown in a dialog (my / their value for each field).
- **Sync triggers**: app start, the `online` event, `visibilitychange` → visible, a 60 s interval while the window is visible, a manual button, Background Sync as a bonus where available.
- **Read models** (dashboard, season overview, statistics) are computed on the server (privacy enforcement); the latest response is cached in IndexedDB for offline browsing. Local calculations (`finance.ts`, the same rules as `money.rs`) provide instant totals in lists and detail views.
- **Logout**: deletes that account's IndexedDB, the read-model cache and unregisters user data from the SW cache (the SW caches only the app shell and static assets, never `/api/*`).
- **PWA**: `vite-plugin-pwa` (Workbox), a manifest with `share_target` (GET `/share` with `title`, `text`, `url`), custom icons (SVG + PNG 192/512 + maskable), `display: standalone`.
- **i18n**: `src/lib/i18n/{cs,en}.ts`, type-checked keys, `Intl.NumberFormat` with the UI language and the instance currency (`src/lib/currency.svelte.ts`, setting `currency`), `Intl.DateTimeFormat` with `timeZone: 'Europe/Prague'`.
- **UI**: Tailwind CSS 4 with tokens (forest green, muted gold, cream, burgundy), light/dark mode following the system plus a manual choice, on desktop a left panel + a detail side panel, on mobile bottom navigation + a "New gift" FAB, keyboard shortcuts, WCAG 2.2 AA (contrast, focus ring, `aria-*`, targets ≥ 24×24 px, ≥ 44 px on mobile).

## Security (summary)

Argon2id (default parameters of the `argon2` crate), a 256-bit session token in an HttpOnly cookie (the DB holds only the SHA-256),
a CSRF token in a header + `Origin` check, login rate limit, CSP `default-src 'self'` without inline scripts,
`X-Frame-Options: DENY`, `Referrer-Policy: same-origin`, `Permissions-Policy`, images re-encoded without metadata,
object-level permission checks on every record. See `SECURITY.en.md`.

## Decisions

| Decision | Reason |
|---|---|
| SPA without SvelteKit | a single Rust server, no Node runtime in production |
| Static files from disk (`/app/static`), not embedded | simpler build and caching, the rootfs is read-only |
| Read models on the server | privacy enforced in one place; offline shows the last state |
| Manifest `gift_ids` instead of gift tombstones | does not reveal the existence or number of hidden gifts |
| Restore via a staged file + restart | no swapping the live DB under a running pool |
| `VACUUM INTO` for backup | a consistent snapshot of a live WAL database without a long write lock |
