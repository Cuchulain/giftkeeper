**Česky** · [English](architecture.en.md)

# Architektura GiftKeeper

GiftKeeper je jedna self-hosted aplikace: Rust server (Axum) servíruje REST API i sestavený
frontend (Svelte 5 SPA/PWA) a ukládá data do SQLite (WAL) v persistentním adresáři `/data`.
Žádné externí služby, CDN ani telemetrie.

```mermaid
flowchart LR
  subgraph Klient[Prohlížeč / PWA]
    UI[Svelte 5 UI] --> Store[IndexedDB<br/>per účet]
    UI --> Queue[Fronta operací]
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
  Proxy[Reverzní proxy HTTPS] --> API
```

## Struktura repozitáře

```
backend/            Rust crate `giftkeeper` (binárka i knihovna pro integrační testy)
  migrations/       SQLx migrace (vkládají se do binárky, běží automaticky při startu)
  src/
    main.rs         CLI: serve (výchozí) | backup | restore
    lib.rs          build_app(state) -> Router (používají i testy)
    config.rs       konfigurace z env proměnných GIFTKEEPER_*
    db.rs           pool (WAL, foreign_keys, busy_timeout), migrace, change seq
    error.rs        AppError -> JSON chyby dle docs/api.md
    auth/           argon2id, sessions, CSRF, rate limit, extractor CurrentUser
    privacy.rs      JEDINÝ zdroj pravidla viditelnosti dárků (SQL fragment)
    money.rs        finanční výpočty v haléřích (i64), alokace sdílených dárků
    entities/       definice synchronizovaných entit, validace, CRUD, merge
    api/            HTTP handlery (auth, users, settings, entities, gifts, events,
                    dashboard, overview, stats, budgets, photos, sync, export, admin)
    photos.rs       dekódování/normalizace obrázků (odstranění EXIF)
    backup.rs       VACUUM INTO snapshot + tar.gz, staged restore
    solstice.rs     výpočet data zimního slunovratu (Meeus) pro šablonu Yule
  tests/            integrační testy (Router + tower::ServiceExt::oneshot, dočasná DB)
frontend/           Vite + Svelte 5 + TypeScript strict + Tailwind CSS 4 + Lucide
  src/lib/          api klient, IndexedDB, sync engine, finance.ts, i18n, router, formáty
  src/routes/       obrazovky
  src/components/   UI komponenty
  e2e/              Playwright testy
scripts/            backup.sh (cron na hostiteli), restore.sh, smoke-test.sh
docs/               dokumentace
Dockerfile          multi-stage (node build → rust build → distroless/debian-slim runtime)
compose.yaml        lokální vývoj/test (OrbStack), port 8787 → 8080
compose.portainer.yaml  produkce, předem sestavený image z GHCR, externí síť proxy
```

## Backend

- **Axum 0.8 + Tokio**, `tower-http` (komprese, trace, limity těla, statické soubory s fallbackem na `index.html`, bezpečnostní hlavičky).
- **SQLx 0.9 + SQLite**: `journal_mode=WAL`, `synchronous=NORMAL`, `foreign_keys=ON`, `busy_timeout=5s`. Migrace `sqlx::migrate!()` při startu. Dotazy výhradně parametrizované; dynamické části SQL (názvy sloupců u PATCH, řazení) jen z whitelistů v kódu.
- **Change sequence**: každá změna synchronizované entity provede `UPDATE change_counter SET seq = seq + 1 RETURNING seq` ve stejné transakci a uloží `seq` k záznamu. Pull vrací záznamy se `seq > since`.
- **Entity engine**: každá synchronizovaná entita má popis polí (typ, validace, kdo smí zapisovat). Stejná logika obsluhuje REST CRUD i sync push (create/update/delete, tříbodový merge na úrovni polí).
- **Soukromí**: `privacy.rs` poskytuje SQL fragment „viditelné dárky pro uživatele X“ (CTE). Každý dotaz pracující s dárky (seznamy, hledání, dashboard, přehledy, statistiky, rozpočty, fotky, historie, exporty, sync) ho musí použít. Testy oprávnění pokrývají každý endpoint.
- **Graceful shutdown**: SIGTERM/SIGINT → `axum::serve(...).with_graceful_shutdown`, pak `pool.close()` (WAL checkpoint).
- **Logování**: `tracing` (JSON nebo text), bez hesel, tokenů, cookies, obsahu poznámek či názvů dárků.

## Frontend

- **Svelte 5 (runes)**, vlastní lehký router nad History API (žádný SvelteKit – server servíruje statické soubory a pro neznámé cesty `index.html`).
- **Data**: IndexedDB (knihovna `idb`) – databáze `giftkeeper-<userId>` se store pro každou entitu, `outbox` (fronta operací), `meta` (cursor, poslední sync), `cache` (poslední odpovědi read-modelů pro offline). Reaktivní vrstva `src/lib/data.svelte.ts` drží entity v `$state` a zapisuje přes `mutate()`.
- **Zápisy** jdou vždy přes outbox: lokální aplikace změny (optimistic) → operace s `op_id`, `base_version`, `base`, `changes` → push hned, je-li online. Neodeslané změny se nikdy tiše nepřepíšou: pull nepřepíše lokální záznam s čekající operací; konflikt z pushe se zobrazí v dialogu (moje / jejich hodnota pro každé pole).
- **Spouštění synchronizace**: start aplikace, `online` event, `visibilitychange` → visible, interval 60 s když je viditelné okno, ruční tlačítko, Background Sync jako bonus kde je.
- **Read-modely** (dashboard, sezónní přehled, statistiky) se počítají na serveru (vynucení soukromí); poslední odpověď se cachuje v IndexedDB pro offline prohlížení. Lokální výpočty (`finance.ts`, stejná pravidla jako `money.rs`) slouží pro okamžité součty v seznamech a detailu.
- **Odhlášení**: smaže IndexedDB daného účtu, cache read-modelů a odregistruje uživatelská data z SW cache (SW cachuje jen app shell a statická aktiva, nikdy `/api/*`).
- **PWA**: `vite-plugin-pwa` (Workbox), manifest se `share_target` (GET `/share` s `title`, `text`, `url`), vlastní ikony (SVG + PNG 192/512 + maskable), `display: standalone`.
- **i18n**: `src/lib/i18n/{cs,en}.ts`, typově kontrolované klíče, `Intl.NumberFormat` s jazykem rozhraní a měnou instance (`src/lib/currency.svelte.ts`, nastavení `currency`), `Intl.DateTimeFormat` s `timeZone: 'Europe/Prague'`.
- **UI**: Tailwind CSS 4 s tokeny (lesní zelená, tlumená zlatá, krémová, bordó), světlý/tmavý režim dle systému + ruční volba, desktop levý panel + detailní postranní panel, mobil spodní navigace + FAB „Přidat dárek“, klávesové zkratky, WCAG 2.2 AA (kontrast, focus ring, `aria-*`, cíle ≥ 24×24 px, na mobilu ≥ 44 px).

## Bezpečnost (souhrn)

Argon2id (výchozí parametry crate `argon2`), session token 256 bit v HttpOnly cookie (DB drží jen SHA-256),
CSRF token v hlavičce + kontrola `Origin`, rate limit přihlášení, CSP `default-src 'self'` bez inline skriptů,
`X-Frame-Options: DENY`, `Referrer-Policy: same-origin`, `Permissions-Policy`, obrázky re-enkódované bez metadat,
objektová kontrola práv u každého záznamu. Viz `SECURITY.md`.

## Rozhodnutí

| Rozhodnutí | Důvod |
|---|---|
| SPA bez SvelteKitu | jeden Rust server, žádný Node runtime v produkci |
| Statické soubory z disku (`/app/static`), ne embed | jednodušší build a cache, rootfs je read-only |
| Read-modely na serveru | soukromí vynucené na jednom místě; offline zobrazí poslední stav |
| Manifest `gift_ids` místo tombstonů dárků | neprozradí existenci ani počet skrytých dárků |
| Restore přes staged soubor + restart | žádná výměna živé DB pod běžícím poolem |
| `VACUUM INTO` pro zálohu | konzistentní snapshot živé WAL databáze bez zámku zápisu na dlouho |
