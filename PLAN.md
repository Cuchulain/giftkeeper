# PLAN – implementační etapy

| Etapa | Obsah | Výstup / ověření |
|---|---|---|
| 0 | AGENTS.md, PLAN.md, TASKS.md, architektura, DB schéma, API kontrakt | `docs/architecture.md`, `docs/api.md`, `backend/migrations/0001_init.sql` |
| 1 | Základ backendu (Axum, SQLx, migrace, konfigurace), setup admina, sessions, CSRF, rate limit, Dockerfile, compose | `cargo test`, `docker compose up`, `/api/health` |
| 2 | Osoby, skupiny, události (šablony, klon z minulého roku, Yule datum), sezóny, dárky (stavy, historie, přesun, společné dárky), rozpočty, finance v haléřích | integrační testy CRUD + finance unit testy |
| 3 | Dashboard, sezónní přehled (matice osoby × události), responzivní UI (desktop panel / mobil karty), vyhledávání a filtry | Playwright desktop + mobil, screenshoty |
| 4 | PWA (manifest, SW, ikony), IndexedDB per účet, outbox, sync pull/push, konflikty, Web Share Target | sync integrační testy, offline E2E |
| 5 | Více uživatelů, sdílení (soukromé/sdílené/vybraní), ochrana překvapení, statistiky, CSV/JSON export, import, záloha/obnova | testy oprávnění pro každý endpoint, test obnovy |
| 6 | Bezpečnostní review, kompletní testy (scénář 1–17), dokumentace, multiarch image, GHA, Portainer stack, finální běh v OrbStacku | výsledky testů, velikost image, RAM |

## Postup
- Etapa 0 ručně (kontrakty), poté paralelně: backend (etapy 1, 2, 5 backend), frontend (etapy 3, 4, 5 UI), infrastruktura a dokumentace (etapy 1 Docker, 6).
- Integrace a E2E po spojení; bezpečnostní review od jiného modelu než autor.
- Detailní stav: `TASKS.md`, kata epic `fn6b`.
