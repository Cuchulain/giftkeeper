[Česky](CHANGELOG.md) · **English**

# Changelog

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versioning follows
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.2.0] – 2026-12-21

### Added

- English version of the documentation (`*.en.md`) with a language switch.
- Language before sign-in follows the browser (Czech/Slovak → Czech, otherwise English), and the login screen has a
  Čeština/English switch.
- Instance currency setting (administrator): CZK, EUR, USD, GBP, CHF, PLN, HUF, SEK, NOK, DKK, RON, CAD, AUD, NZD.
  Amounts are not converted, only relabeled. `GET /api/settings` returns the `currencies` list.

### Changed

- Money fields use the decimal separator of the UI language and show the instance currency's symbol in that language
  (for example `Kč` in Czech, `CZK` in English).
- `PATCH /api/settings` only accepts a currency from the `currencies` list (previously any three-letter code).
- The app description in the PWA manifest is in English.

## [0.1.0] – 2026-12-21

### Added

- Rust server (Axum, SQLx, SQLite in WAL mode) with automatic migrations and graceful shutdown on SIGTERM.
- First run: creating the administrator via `/api/setup` (optional `GIFTKEEPER_SETUP_TOKEN`), no default password.
- Login (Argon2id), sessions in an HttpOnly cookie (only the SHA-256 of the token in the database), CSRF token and `Origin` check,
  limiting of repeated failed logins.
- User management by the administrator, administrator and member roles, linking an account to a person.
- People, groups, events (Yule/Christmas/birthday/name day/anniversary/custom templates, astronomical Yule date,
  cloning from last year), seasons.
- Gifts: statuses with history, priority, prices, payment status, refunds, delivery, hiding place, photos,
  shared gifts with an equal or manual split of the price, search and filters.
- Surprise protection: gift visibility enforced by a single SQL fragment on all endpoints
  (lists, overviews, statistics, budgets, photos, history, exports, sync).
- Finances in whole hellers: planned, committed, paid, refunded, expected; budgets per person, event, season and year.
- Dashboard, season overview person × event, statistics with year-over-year comparison.
- Coverage of people × events of the current season directly on the dashboard; people sorted by readiness; click-through to a person's
  gifts in the season.
- Editing a gift directly from the list, returning to the list with filters preserved.
- Photos: magic-byte check, re-encoding to JPEG without EXIF/GPS, thumbnails.
- Sync protocol (pull/push, field-level merging, conflicts), offline PWA with IndexedDB per account.
- Web Share Target for sharing links from Android into the app.
- CSV and JSON export, JSON import, printing the overview.
- Backup (`VACUUM INTO` + photos) and restore: in the app and via the `giftkeeper backup` / `restore` commands,
  `giftkeeper set-password` for restoring administrator access.
- Docker image (multi-stage, distroless, non-root, read-only rootfs, healthcheck) for linux/amd64 and linux/arm64,
  `compose.yaml` for OrbStack, `compose.portainer.yaml` for production, GitHub Actions (CI, publishing to GHCR,
  stack redeploy via Portainer webhook).
- Scripts `scripts/backup.sh`, `scripts/restore.sh`, `scripts/smoke-test.sh`.
- Czech documentation including a user guide; Czech and English interface.
