**Česky** · [English](CHANGELOG.en.md)

# Changelog

Formát vychází z [Keep a Changelog](https://keepachangelog.com/cs/1.1.0/), verzování dle
[Semantic Versioning](https://semver.org/lang/cs/).

## [Unreleased]

## [0.2.0] – 2026-12-21

### Added

- Anglická verze dokumentace (`*.en.md`) s přepínačem jazyka.
- Jazyk před přihlášením podle prohlížeče (čeština/slovenština → čeština, jinak angličtina) a přepínač
  Čeština/English na přihlašovací obrazovce.
- Nastavení měny instance (správce): CZK, EUR, USD, GBP, CHF, PLN, HUF, SEK, NOK, DKK, RON, CAD, AUD, NZD.
  Částky se nepřepočítávají, jen přeznačí. `GET /api/settings` vrací seznam `currencies`.

### Changed

- Pole pro částky používají oddělovač desetin podle jazyka rozhraní a symbol měny instance v tomto jazyce
  (např. `Kč` česky, `CZK` anglicky).
- `PATCH /api/settings` přijme jen měnu ze seznamu `currencies` (dřív jakýkoli třípísmenný kód).
- Popis aplikace v manifestu PWA je anglicky.

## [0.1.0] – 2026-12-21

### Added

- Rust server (Axum, SQLx, SQLite ve WAL režimu) s automatickými migracemi a řádným ukončením na SIGTERM.
- První spuštění: založení správce přes `/api/setup` (volitelný `GIFTKEEPER_SETUP_TOKEN`), žádné výchozí heslo.
- Přihlášení (Argon2id), sessions v HttpOnly cookie (v databázi jen SHA-256 tokenu), CSRF token a kontrola `Origin`,
  omezení opakovaných neúspěšných přihlášení.
- Správa uživatelů správcem, role správce a člen, propojení účtu s osobou.
- Osoby, skupiny, události (šablony Yule/Vánoce/narozeniny/svátek/výročí/vlastní, astronomické datum Yule,
  klonování z minulého roku), sezóny.
- Dárky: stavy s historií, priorita, ceny, stav platby, vrácení peněz, doručení, místo ukrytí, fotografie,
  společné dárky s rovným nebo ručním rozdělením ceny, vyhledávání a filtry.
- Ochrana překvapení: viditelnost dárků vynucená jedním SQL fragmentem na všech endpointech
  (seznamy, přehledy, statistiky, rozpočty, fotky, historie, exporty, synchronizace).
- Finance v celých haléřích: plánováno, závazně, zaplaceno, vráceno, očekáváno; rozpočty osoby, události, sezóny a roku.
- Přehled (dashboard), sezónní přehled osoba × událost, statistiky s meziročním porovnáním.
- Pokrytí osob × událostí aktuální sezóny přímo na přehledu; řazení osob podle připravenosti; proklik na dárky
  osoby v sezóně.
- Úprava dárku přímo ze seznamu s návratem do seznamu se zachovanými filtry.
- Fotografie: kontrola magic bytes, překódování do JPEG bez EXIF/GPS, náhledy.
- Synchronizační protokol (pull/push, slučování na úrovni polí, konflikty), offline PWA s IndexedDB na účet.
- Web Share Target pro sdílení odkazů z Androidu do aplikace.
- Export CSV a JSON, import JSON, tisk přehledu.
- Záloha (`VACUUM INTO` + fotografie) a obnova: v aplikaci i příkazy `giftkeeper backup` / `restore`,
  `giftkeeper set-password` pro obnovu přístupu správce.
- Docker image (multi-stage, distroless, non-root, read-only rootfs, healthcheck) pro linux/amd64 a linux/arm64,
  `compose.yaml` pro OrbStack, `compose.portainer.yaml` pro produkci, GitHub Actions (CI, publikace do GHCR,
  redeploy stacku přes Portainer webhook).
- Skripty `scripts/backup.sh`, `scripts/restore.sh`, `scripts/smoke-test.sh`.
- Česká dokumentace včetně uživatelské příručky; české a anglické rozhraní.
