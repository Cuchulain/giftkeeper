**Česky** · [English](database.en.md)

# Databáze GiftKeeper

SQLite v režimu WAL (`journal_mode=WAL`, `synchronous=NORMAL`, `foreign_keys=ON`, `busy_timeout=5s`), soubor
`$GIFTKEEPER_DATA_DIR/giftkeeper.db`. Schéma vzniká výhradně migracemi v `backend/migrations/` (SQLx), které jsou
součástí binárky a běží automaticky při startu. Dotazy jsou jen parametrizované; dynamické části SQL (názvy
sloupců u zápisů) pocházejí z whitelistu popisů polí v `backend/src/entities/defs.rs`.

## Konvence

| Téma | Pravidlo |
|---|---|
| Identifikátory | UUID jako text (malá písmena, s pomlčkami). Klient smí ID u synchronizovaných entit generovat sám. |
| Peníze | `INTEGER` v setinách měny instance (nastavení `currency`, výchozí CZK: haléře; `12900` = 129,00 Kč), nikdy `REAL`. Hodnoty `0 … 100 000 000 000`. V kódu `i64`. |
| Datum | `TEXT` `YYYY-MM-DD`; opakující se datum bez roku `--MM-DD` (`birth_date`, `name_day`). |
| Časová značka | `TEXT` RFC 3339 UTC s milisekundami (`2026-12-20T16:00:00.000Z`) – řadí se lexikograficky. |
| Boolean | `INTEGER` 0/1 s `CHECK`; v API JSON boolean. |
| „Dnes“ | Počítá se v časovém pásmu z `settings.timezone` (výchozí `Europe/Prague`); stejné pásmo se používá pro datum zimního slunovratu (šablona Yule). |
| JSON v DB | Pouze `settings.value` a `sync_ops.response`. |

## Synchronizace: `version`, `seq`, `deleted_at`

Tabulky `groups`, `people`, `seasons`, `events`, `event_recipients` a `gifts` (synchronizované entity) mají společné sloupce:

- `version` – počítadlo optimistického zamykání; začíná na 1, každá změna ho zvýší o 1. Klient posílá `version`, ze které editoval; neshoda → `409 version_conflict` (REST) nebo třícestný merge (sync push).
- `seq` – globální pořadí změn. Každá změna (včetně soft delete a kaskád) provede v **téže transakci** `UPDATE change_counter SET seq = seq + 1 RETURNING seq` a uloží výsledek do záznamů, kterých se týká. `GET /api/sync/pull?since=N` vrací záznamy se `seq > N`; `cursor` je hodnota `change_counter.seq` na začátku čtecí transakce.
- `deleted_at` – soft delete = tombstone. Smazaný záznam zůstává v tabulce se `seq` > 0, takže ho klient najde v `deleted[...]` seznamu delta pullu. Plný pull (`since=0`) tombstony nevrací. Dárky tombstone seznam nemají: klient maže vše, co není v manifestu `gift_ids`.
- Zápisy běží v transakci `BEGIN IMMEDIATE` (jeden zapisovatel; žádné odložené povýšení zámku).
- Změna `seq` **bez** změny `version` se používá, když se nemění data záznamu, ale to, co z něj uživatel vidí: po změně vazby uživatele na osobu (`users.person_id`) se přečíslují všechny živé dárky a dotčené osoby / příjemci (znovu se stáhnou s aktuální viditelností a maskováním).

### Kaskády při mazání (soft delete)

| Mazaná entita | Co se stane se závislými záznamy (vždy s `version + 1` a novým `seq`) |
|---|---|
| `groups` | `people.group_id` → `NULL` |
| `people` | příjemci události (`event_recipients`) osoby dostanou tombstone; `events.person_id` → `NULL`; dárky, které osobu mají mezi příjemci, se přečíslují (v API zmizí z `recipients`). **Řádky `gift_recipients` zůstávají** – kdyby se smazaly, dárek určený smazané osobě by se najednou zobrazil uživateli propojenému s touto osobou (pravidlo 3 soukromí). |
| `seasons` | `events.season_id` → `NULL` |
| `events` | `gifts.event_id` → `NULL`; příjemci události dostanou tombstone |
| `event_recipients`, `gifts` | jen vlastní tombstone |

Smazání uživatele (`DELETE /api/users/:id`) je tvrdé (`DELETE`): jeho dárky, relace, fotky a záznamy `sync_ops` zmizí přes `ON DELETE CASCADE`; fotky se předtím odpojí od osob/dárků (s bumpem verze) a soubory se smažou z disku.

## Tabulky

### `change_counter`
Jediný řádek (`id = 1`) s globálním počítadlem `seq`.

### `settings`
`key` / `value` (JSON). Klíče: `currency` (`"CZK"`; jen měny se dvěma desetinnými místy, seznam v `backend/src/api/settings.rs`), `timezone` (`"Europe/Prague"`), `default_locale` (`"cs"`).

### `users`
| Sloupec | Význam |
|---|---|
| `id`, `username` | přihlašovací jméno je unikátní bez ohledu na velikost písmen (`COLLATE NOCASE`) |
| `display_name`, `locale` (`cs`/`en`) | zobrazované jméno a jazyk UI |
| `password_hash` | Argon2id PHC řetězec; nikdy se nevrací API ani neloguje |
| `role` | `admin` / `member`; role **nedává žádná práva k dárkům** |
| `person_id` | osoba, kterou uživatel „je“ (unikátní, částečný index). **Citlivé pro soukromí** – rozhoduje, které dárky uživatel nevidí a které rozpočty se maskují |
| `disabled` | zakázaný uživatel se nemůže přihlásit; při zákazu se mažou jeho relace |

### `sessions`
`token_hash` = hex SHA-256 náhodného 256bitového tokenu (token samotný se neukládá), `csrf_token` (vázaný na relaci), `created_at`, `last_seen_at`, `expires_at`. Klouzavá expirace: `expires_at` i cookie se prodlužují nejvýše jednou za 5 minut. Hodinový úklid maže prošlé relace.

### `photos`
Metadata fotek (`owner_id`, `width`, `height`, `byte_size`, `content_type = image/jpeg`). Soubory jsou v `$DATA_DIR/photos/<id>.jpg` (max 1600 px) a `<id>.thumb.jpg` (max 400 px), bez EXIF/GPS. Přístup k fotce se řídí tím, k čemu je přiřazena (osoba → všichni, dárek → jen viditelný dárek, nepoužitá → jen nahrávající).

### `groups`
`name`, `builtin` (`family`/`friends`/`other` – klíč pro lokalizovaný název výchozí skupiny; klient ho nemění), `sort_order`. Migrace vkládá tři výchozí skupiny s pevnými ID `00000000-0000-4000-8000-00000000000{1,2,3}`.

### `people`
Obdarovávané osoby: `name`, `nickname`, `photo_id`, `avatar_color`, `birth_date`, `name_day`, `group_id`, `notes`, `interests`, `favorite_colors`, `clothing_size`, `shoe_size`, `archived`, `created_by`.
`default_budget` je **maskovaný** (v API `null`) pro uživatele, který je s osobou propojen; hodnota v DB zůstává.

### `seasons`
`name`, `year`, `budget` (rozpočet sezóny), `notes`, `archived`, `created_by`.

### `events`
`name`, `kind` (`yule`/`christmas`/`birthday`/`nameday`/`anniversary`/`custom`), `date`, `year` (rok, do kterého se události počítají do přehledů; ve výchozím stavu rok z `date`), `icon`, `color`, `budget`, `notes`, `recurring`, `status` (`active`/`completed`/`archived`), `season_id`, `person_id` (osoba, které se událost týká), `source_event_id` (z jaké události vznikl klon), `created_by`.

### `event_recipients`
Kdo je u události obdarovávaný: `event_id`, `person_id`, `budget` (**maskovaný** pro propojeného uživatele). Unikátní `(event_id, person_id)` pro živé záznamy (částečný index) – po smazání lze přidat znovu.

### `gifts`
| Sloupec | Význam |
|---|---|
| `owner_id` | uživatel, který dárek vytvořil; jen on mění `visibility`, `shared_with`, `private_note` a maže dárek |
| `title`, `description`, `category`, `priority` | popis |
| `event_id` | událost (nepovinná – nápady bez události se nezapočítávají do součtů); rok dárku = `events.year` |
| `estimated_price`, `actual_price`, `shipping_cost`, `refunded_amount` | haléře; `price = actual ?? estimated ?? 0`, `total = price + shipping` |
| `payment_status` | `unpaid`/`paid`/`refunded` |
| `status` | `idea`, `selected`, `ordered`, `shipping`, `delivered`, `wrapped`, `given`, `cancelled`, `returned` |
| `store`, `url`, `order_number`, `tracking_url`, `ordered_at`, `expected_delivery_at`, `delivered_at` | objednávka a doručení (data jako `YYYY-MM-DD`) |
| `hiding_place`, `purchased_by`, `wrapped_by`, `photo_id` | logistika |
| `private_note` | **jen vlastník** – ostatním se vrací `null`, nehledá se v něm pro ně |
| `split_mode` | `equal` / `manual` – jak se částka sdíleného dárku dělí mezi příjemce |
| `visibility` | `private` (jen vlastník), `shared` (všichni kromě propojených příjemců), `selected` (jen vlastník a `gift_shares`) |

### `gift_recipients`
`gift_id`, `person_id`, `share_amount` (haléře; povinné při `split_mode = manual`, slouží jako váha dělení). Řádky smazaných osob se záměrně zachovávají (viz kaskády). **Citlivé pro soukromí:** jsou součástí pravidla viditelnosti.

### `gift_shares`
`gift_id`, `user_id` – explicitní sdílení. Jediný způsob, jak dárek zpřístupnit uživateli propojenému s některým z příjemců. Při přepnutí `visibility` na `private` se řádky mažou.

### `gift_status_history`
Záznam každé změny stavu dárku včetně založení (`from_status` = `NULL`): `to_status`, `changed_by`, `changed_at`. Dostupné jen přes viditelný dárek.

### `year_budgets`
Roční rozpočet (`year`, `budget`).

### `sync_ops`
Log idempotence pro `POST /api/sync/push`: `op_id` (klientské UUID), `user_id`, `created_at`, `response` (JSON výsledku operace). Ukládají se výsledky `applied` a `conflict`; zamítnuté operace ne. Záznamy starší 30 dnů maže hodinový úklid.

## Pravidlo viditelnosti dárků (privacy)

Jediný zdroj je `backend/src/privacy.rs` (CTE `visible_gifts`, parametry `?1` = uživatel, `?2` = jeho `person_id`). Dárek je viditelný, pokud není smazán a:

1. `gifts.owner_id` = uživatel, nebo
2. uživatel je v `gift_shares` dárku, nebo
3. `visibility = 'shared'` a uživatel nemá `person_id`, nebo jeho osoba není v `gift_recipients` dárku.

Sloupce, na kterých pravidlo závisí a jejichž změna proto mění, co kdo vidí: `gifts.owner_id`, `gifts.visibility`, `gifts.deleted_at`, `gift_recipients.*`, `gift_shares.*`, `users.person_id`. Maskovaná pole: `people.default_budget`, `event_recipients.budget` (pro vlastní osobu uživatele), `gifts.private_note` a `gift_shares` (jen pro vlastníka).

## Migrace – pravidla

- Existující migrace (`0001_init.sql` …) se **nikdy neupravují** (SQLx kontroluje checksum a start by selhal). Změny schématu = nový soubor `NNNN_popis.sql` s vyšším číslem.
- Migrace běží při startu v jedné transakci na migraci; po úspěchu je zapsána do `_sqlx_migrations`. Opakovaný start je no-op.
- Migrace jsou jen „dopředu“. Návrat na starší verzi aplikace se dělá obnovou zálohy z doby před aktualizací (`docs/backup-restore.md`); starší binárka odmítne databázi s migrací, kterou nezná.
- Před nasazením migrace, která přepisuje data, udělejte zálohu (`giftkeeper backup --output …`).
- Migrace nikdy nevkládají testovací data; seed je jen v testech.
- Záloha (`tar.gz`) nese seznam aplikovaných migrací; obnova odmítne databázi s migrací, kterou tato verze nezná nebo má jiný checksum, a databázi, která neprojde `PRAGMA integrity_check`.
