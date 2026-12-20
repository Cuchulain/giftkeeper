# TASKS – průběžný checklist

Legenda: [x] hotovo a ověřeno · [ ] zbývá · [!] nelze dokončit (důvod uveden)

## Etapa 0 – návrh
- [x] AGENTS.md, PLAN.md, TASKS.md
- [x] DB schéma `backend/migrations/0001_init.sql`
- [x] API kontrakt `docs/api.md` (vč. pravidel soukromí a financí)
- [x] Architektura `docs/architecture.md`

## Etapa 1 – základ, backend, DB, autentizace, Docker
- [x] Cargo projekt, konfigurace, pool SQLite WAL, migrace při startu
- [x] Setup prvního admina, login/logout, sessions, CSRF, rate limit
- [x] Správa uživatelů adminem, zakázaná registrace
- [x] Bezpečnostní hlavičky, CSP, statické soubory + SPA fallback
- [x] Dockerfile (multi-stage, non-root, read-only), compose.yaml, healthcheck, graceful shutdown

## Etapa 2 – osoby, události, sezóny, dárky, rozpočty
- [x] Entity engine (CRUD, validace, verze, interní seq + opaque sync cursor)
- [x] Osoby + skupiny (vlastní skupiny), fotky
- [x] Události (šablony, Yule datum, klonování z předchozího roku), sezóny
- [x] Dárky (stavy, historie, přesun mezi událostmi, společné dárky, rozdělení ceny)
- [x] Rozpočty (osoba/událost/sezóna/rok), finance v haléřích

## Etapa 3 – dashboard, přehled, UI, hledání
- [x] Dashboard API + UI
- [x] Sezónní přehled API + UI (tabulka / karty)
- [x] Responzivní layout, světlý/tmavý režim, klávesové zkratky
- [x] Vyhledávání a filtry (API i offline v UI)

## Etapa 4 – PWA, offline, sync
- [x] Manifest, ikony, service worker, offline app shell
- [x] IndexedDB per účet, outbox, pull/push, konflikty, mazání
- [x] Indikátor synchronizace, ruční sync, poslední sync
- [x] Web Share Target + ruční vložení URL

## Etapa 5 – více uživatelů, soukromí, statistiky, export
- [x] Sdílení dárků (soukromé/sdílené/vybraní), propojení účtu s osobou
- [x] Ochrana překvapení na všech endpointech + testy
- [x] Statistiky a grafy, meziroční porovnání
- [x] CSV/JSON export, JSON import, tisk přehledu a nákupního seznamu
- [x] Záloha (VACUUM INTO + fotky), obnova, `scripts/backup.sh`

## Etapa 6 – bezpečnost, testy, dokumentace, produkce
- [x] Rust unit + integrační testy, testy migrací, oprávnění, sync, financí, obnovy
- [x] Frontend unit testy, Playwright E2E (scénář 1–17, desktop + mobil), screenshoty
- [x] Bezpečnostní review, SECURITY.md
- [x] Dokumentace (README, docs/*)
- [x] GHA multiarch build + GHCR, compose.portainer.yaml
- [x] Docker build, compose smoke test, restart bez ztráty dat, běh na http://localhost:8787
