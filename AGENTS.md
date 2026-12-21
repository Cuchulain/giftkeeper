# AGENTS.md – pravidla projektu GiftKeeper

## Kontrakty (zdroj pravdy)
- `docs/api.md` – REST/sync API, pravidla soukromí a financí (normativní). Změna API = nejdřív úprava tohoto souboru.
- `backend/migrations/` – databázové schéma. Existující migrace se nikdy nemění, jen se přidávají nové.
- `docs/architecture.md` – struktura a rozhodnutí.

## Jazyk
- Kód, identifikátory, komentáře, commit zprávy: anglicky.
- Uživatelská a provozní dokumentace (`README.md`, `SECURITY.md`, `CHANGELOG.md`, `docs/*.md`): česky a k ní anglický
  sourozenec `*.en.md` (u `docs/user-guide.cs.md` je to `docs/user-guide.en.md`) s přepínačem jazyka na prvním řádku.
  Změna jedné verze = stejná změna v druhé. `docs/api.md` je jen anglicky. Interní soubory (`AGENTS.md`, `PLAN.md`,
  `TASKS.md`, `HANDOFF.md`) jen česky.
- UI: čeština výchozí, angličtina jako druhý jazyk; všechny texty přes i18n klíče.

## Nepřekročitelná pravidla
1. **Soukromí**: viditelnost dárků se počítá jen přes `backend/src/privacy.rs`. Každý nový endpoint s daty dárků musí mít test, že obdarovaný nevidí skrytý dárek ani nepřímo (počty, součty, fotky, historie, export, sync).
2. **Peníze**: vždy `i64` haléře (backend) / celá čísla `number` (frontend, `Number.isSafeInteger`). Žádné floaty v aritmetice. Parsování vstupu „129,50“ → 12950 přes řetězce.
3. **SQL**: jen parametrizované dotazy; dynamické sloupce jen z whitelistu.
4. **Žádné** výchozí heslo, telemetrie, externí CDN/fonty/skripty, citlivá data v logu.
5. Testovací data se nikdy automaticky nevkládají do produkční DB (seed jen v testech / explicitním dev skriptu).
6. Žádné placeholdery, fake API ani nefunkční tlačítka. Co nejde dokončit, zapiš do `TASKS.md` s důvodem.

## Příkazy
```sh
# backend
cd backend && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
# frontend
cd frontend && pnpm install && pnpm check && pnpm test && pnpm build
# e2e (spustí server s dočasnou DB)
cd frontend && pnpm e2e
# docker
docker compose up -d --build   # http://localhost:8787
scripts/smoke-test.sh
```

## Práce
- Úkoly se evidují v `kata` (projekt `giftkeeper`) a v `TASKS.md` (checklist pro člověka).
- Před koncem relace s nedokončenou prací aktualizuj `HANDOFF.md`.
- Produkční publikace image / nasazení na VPS jen na výslovný pokyn.
