**Česky** · [English](development.en.md)

# Vývoj

## Požadavky

- Rust (stable, edice 2024; ověřeno s 1.100), `cargo`.
- Node 26 (LTS) a pnpm 12 (`corepack` už Node 25+ nedodává: `npm i -g pnpm`).
- Docker s Compose pro sestavení image a smoke test.
- Volitelně `shellcheck`, `actionlint`, `hadolint` pro skripty, workflow a Dockerfile.

## Spuštění ve vývoji

Dvě okna terminálu:

```sh
# 1) backend na 127.0.0.1:8080 s lokální databází ve složce ./data (ignorovaná gitem)
cd backend
GIFTKEEPER_DATA_DIR=../data GIFTKEEPER_BIND=127.0.0.1:8080 GIFTKEEPER_COOKIE_SECURE=false cargo run

# 2) frontend (Vite, port 5173, /api se proxyuje na 127.0.0.1:8080)
cd frontend
pnpm install
pnpm dev
```

Otevřete <http://localhost:5173>. Cookie `Secure` je ve vývoji vypnutá, protože se jede po HTTP.
Výchozí `GIFTKEEPER_DATA_DIR` je `/data`, ve vývoji ho tedy vždy přepište. Všechny proměnné jsou v `.env.example`.

První účet vytvoříte v aplikaci stejně jako v produkci. Testovací data se do produkční databáze nikdy
nevkládají automaticky (seed patří jen do testů nebo do explicitního vývojového skriptu).

## Testy a kontroly

```sh
# backend
cd backend && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test

# frontend
cd frontend && pnpm install && pnpm check && pnpm test && pnpm build

# e2e (Playwright proti běžícímu serveru s čerstvou databází)
cd frontend && pnpm exec playwright install chromium   # jednou
E2E_BASE_URL=http://127.0.0.1:8080 pnpm e2e

# Docker
docker compose up -d --build   # http://localhost:8787
scripts/smoke-test.sh          # oddělená instance, vlastní svazek a port
```

E2E testy zakládají prvního správce, proto potřebují prázdnou databázi. Postup stejný jako v CI:
sestavte frontend (`pnpm build`), spusťte binárku s dočasným adresářem
(`GIFTKEEPER_DATA_DIR=$(mktemp -d) GIFTKEEPER_STATIC_DIR=frontend/dist GIFTKEEPER_COOKIE_SECURE=false
GIFTKEEPER_BIND=127.0.0.1:8080 backend/target/release/giftkeeper`) a pak spusťte `pnpm e2e`.
Testy běží ve dvou projektech Playwrightu: desktop a mobil (Pixel 7).

## Struktura repozitáře

```
backend/         Rust crate `giftkeeper` (binárka i knihovna), migrations/, tests/
frontend/        Vite + Svelte 5 + TypeScript + Tailwind CSS 4 (src/, e2e/)
scripts/         backup.sh, restore.sh, smoke-test.sh
docs/            dokumentace (api.md a architecture.md jsou kontrakt)
Dockerfile       node (frontend) → rust (backend) → distroless
compose.yaml     lokální provoz (OrbStack), port 8787
compose.portainer.yaml   produkční stack z image v GHCR
.github/workflows/       ci.yml (testy), docker.yml (multi-arch image do GHCR)
```

Podrobnosti o modulech: [architecture.md](architecture.md). Příkazy příkazové řádky binárky:
`serve` (výchozí), `backup --output <soubor>`, `restore <soubor>`, `healthcheck`, `set-password <uživatel>`.

## Image a CI

- `Dockerfile` je víceúrovňový; pro závislosti Rustu se nejdřív přeloží prázdný projekt s manifesty, takže změna
  zdrojů nepřekládá závislosti. `backend/Cargo.toml` proto musí mít `src/lib.rs` i `src/main.rs` na výchozích místech
  a `backend/Cargo.lock` musí být v gitu (build běží s `--locked`; stejně frontend s `pnpm install --frozen-lockfile`).
- Verze `pnpm` a Node pro image jsou v `ARG` v Dockerfile (`PNPM_VERSION`, `NODE_VERSION`) a v `env` v `.github/workflows/ci.yml`;
  měňte je společně.
- `ci.yml` běží na push do `main` a pull requesty: backend (fmt, clippy, test), frontend (check, test, build),
  e2e proti release binárce. `docker.yml` sestaví image nativně pro amd64 a arm64, v PR jen sestaví, na `main` publikuje `edge`,
  na tagu `vX.Y.Z` verzované tagy a `latest` do `ghcr.io/<vlastník>/giftkeeper`.
- Vydání: aktualizujte `CHANGELOG.md` a verzi v `backend/Cargo.toml` a `frontend/package.json`, vytvořte tag `vX.Y.Z`.

## Konvence (z AGENTS.md)

- Kód, identifikátory, komentáře a commit zprávy anglicky; uživatelská a provozní dokumentace česky a anglicky
  (anglická verze v sourozeneckém souboru `*.en.md`, obě udržujte ve shodě; `api.md` je jen anglicky).
- UI: čeština výchozí, angličtina druhá; všechny texty přes i18n klíče.
- **Soukromí**: viditelnost dárků se počítá jen přes `backend/src/privacy.rs`. Každý nový endpoint s daty dárků
  potřebuje test, že obdarovaný skrytý dárek nevidí ani nepřímo (počty, součty, fotky, historie, export, sync).
- **Peníze**: `i64` haléře na backendu, celá čísla (`Number.isSafeInteger`) ve frontendu; žádné floaty;
  vstup „129,50“ se převádí řetězcově na 12950.
- **SQL**: jen parametrizované dotazy; dynamické sloupce jen z whitelistu. SQLx se používá s dotazy ověřovanými za běhu
  (`query`, `query_as`), bez maker `query!`, takže build nepotřebuje databázi.
- Migrace: existující se nikdy nemění, jen se přidávají nové (`backend/migrations/`).
- Žádné výchozí heslo, telemetrie, externí CDN, fonty ani skripty (CSP je striktní).
- Žádné placeholdery a nefunkční tlačítka; co nelze dokončit, patří do `TASKS.md` s důvodem.
- Změna API = nejdřív úprava `docs/api.md`.
