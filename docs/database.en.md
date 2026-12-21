[Česky](database.md) · **English**

# GiftKeeper database

SQLite in WAL mode (`journal_mode=WAL`, `synchronous=NORMAL`, `foreign_keys=ON`, `busy_timeout=5s`), file
`$GIFTKEEPER_DATA_DIR/giftkeeper.db`. The schema is created exclusively by migrations in `backend/migrations/` (SQLx), which are
embedded in the binary and run automatically at startup. Queries are parameterized only; the dynamic parts of SQL (column
names in writes) come from the whitelist of field descriptions in `backend/src/entities/defs.rs`.

## Conventions

| Topic | Rule |
|---|---|
| Identifiers | UUID as text (lowercase, with hyphens). The client may generate IDs for synced entities itself. |
| Money | `INTEGER` in hundredths of the instance currency (setting `currency`, default CZK: hellers; `12900` = 129.00 CZK), never `REAL`. Values `0 … 100 000 000 000`. `i64` in code. |
| Date | `TEXT` `YYYY-MM-DD`; a recurring date without a year `--MM-DD` (`birth_date`, `name_day`). |
| Timestamp | `TEXT` RFC 3339 UTC with milliseconds (`2026-12-20T16:00:00.000Z`) – sorts lexicographically. |
| Boolean | `INTEGER` 0/1 with `CHECK`; a JSON boolean in the API. |
| "Today" | Computed in the time zone from `settings.timezone` (default `Europe/Prague`); the same zone is used for the winter solstice date (Yule template). |
| JSON in the DB | Only `settings.value` and `sync_ops.response`. |

## Sync: `version`, `seq`, `deleted_at`

The tables `groups`, `people`, `seasons`, `events`, `event_recipients` and `gifts` (synced entities) share these columns:

- `version` – optimistic locking counter; starts at 1, every change increases it by 1. The client sends the `version` it edited from; a mismatch → `409 version_conflict` (REST) or a three-way merge (sync push).
- `seq` – global change order. Every change (including soft delete and cascades) runs `UPDATE change_counter SET seq = seq + 1 RETURNING seq` in the **same** transaction and stores the result in the affected records. `GET /api/sync/pull?since=N` returns records with `seq > N`; `cursor` is the value of `change_counter.seq` at the start of the read transaction.
- `deleted_at` – soft delete = tombstone. A deleted record stays in the table with `seq` > 0, so the client finds it in the `deleted[...]` list of the delta pull. A full pull (`since=0`) does not return tombstones. Gifts have no tombstone list: the client deletes everything that is not in the `gift_ids` manifest.
- Writes run in a `BEGIN IMMEDIATE` transaction (a single writer; no deferred lock upgrade).
- A `seq` change **without** a `version` change is used when the record's data does not change, but what a user sees of it does: after a user's link to a person (`users.person_id`) changes, all live gifts and the affected people / recipients are renumbered (they are fetched again with the current visibility and masking).

### Cascades on delete (soft delete)

| Deleted entity | What happens to dependent records (always with `version + 1` and a new `seq`) |
|---|---|
| `groups` | `people.group_id` → `NULL` |
| `people` | the person's event recipients (`event_recipients`) get a tombstone; `events.person_id` → `NULL`; gifts that have the person among their recipients are renumbered (the person disappears from `recipients` in the API). **The `gift_recipients` rows stay** – if they were deleted, a gift intended for the deleted person would suddenly appear to the user linked to that person (privacy rule 3). |
| `seasons` | `events.season_id` → `NULL` |
| `events` | `gifts.event_id` → `NULL`; the event's recipients get a tombstone |
| `event_recipients`, `gifts` | only their own tombstone |

Deleting a user (`DELETE /api/users/:id`) is hard (`DELETE`): their gifts, sessions, photos and `sync_ops` records disappear via `ON DELETE CASCADE`; photos are first detached from people/gifts (with a version bump) and the files are deleted from disk.

## Tables

### `change_counter`
A single row (`id = 1`) with the global `seq` counter.

### `settings`
`key` / `value` (JSON). Keys: `currency` (`"CZK"`; only currencies with two minor digits, list in `backend/src/api/settings.rs`), `timezone` (`"Europe/Prague"`), `default_locale` (`"cs"`).

### `users`
| Column | Meaning |
|---|---|
| `id`, `username` | the username is unique regardless of letter case (`COLLATE NOCASE`) |
| `display_name`, `locale` (`cs`/`en`) | display name and UI language |
| `password_hash` | Argon2id PHC string; never returned by the API or logged |
| `role` | `admin` / `member`; the role **grants no rights to gifts** |
| `person_id` | the person the user "is" (unique, partial index). **Privacy-sensitive** – it decides which gifts the user does not see and which budgets are masked |
| `disabled` | a disabled user cannot sign in; their sessions are deleted when disabling |

### `sessions`
`token_hash` = hex SHA-256 of a random 256-bit token (the token itself is not stored), `csrf_token` (bound to the session), `created_at`, `last_seen_at`, `expires_at`. Sliding expiry: `expires_at` and the cookie are extended at most once every 5 minutes. An hourly cleanup deletes expired sessions.

### `photos`
Photo metadata (`owner_id`, `width`, `height`, `byte_size`, `content_type = image/jpeg`). Files are in `$DATA_DIR/photos/<id>.jpg` (max 1600 px) and `<id>.thumb.jpg` (max 400 px), without EXIF/GPS. Access to a photo is governed by what it is attached to (person → everyone, gift → only a visible gift, unused → only the uploader).

### `groups`
`name`, `builtin` (`family`/`friends`/`other` – the key for the localized name of a default group; the client does not change it), `sort_order`. The migration inserts three default groups with fixed IDs `00000000-0000-4000-8000-00000000000{1,2,3}`.

### `people`
People who receive gifts: `name`, `nickname`, `photo_id`, `avatar_color`, `birth_date`, `name_day`, `group_id`, `notes`, `interests`, `favorite_colors`, `clothing_size`, `shoe_size`, `archived`, `created_by`.
`default_budget` is **masked** (`null` in the API) for the user linked to the person; the value in the DB remains.

### `seasons`
`name`, `year`, `budget` (season budget), `notes`, `archived`, `created_by`.

### `events`
`name`, `kind` (`yule`/`christmas`/`birthday`/`nameday`/`anniversary`/`custom`), `date`, `year` (the year in whose overviews the event is counted; by default the year from `date`), `icon`, `color`, `budget`, `notes`, `recurring`, `status` (`active`/`completed`/`archived`), `season_id`, `person_id` (the person the event concerns), `source_event_id` (the event a clone was created from), `created_by`.

### `event_recipients`
Who receives gifts at an event: `event_id`, `person_id`, `budget` (**masked** for the linked user). Unique `(event_id, person_id)` for live records (partial index) – after deletion it can be added again.

### `gifts`
| Column | Meaning |
|---|---|
| `owner_id` | the user who created the gift; only they change `visibility`, `shared_with`, `private_note` and delete the gift |
| `title`, `description`, `category`, `priority` | description |
| `event_id` | event (optional – ideas without an event are not counted in totals); the gift's year = `events.year` |
| `estimated_price`, `actual_price`, `shipping_cost`, `refunded_amount` | hellers; `price = actual ?? estimated ?? 0`, `total = price + shipping` |
| `payment_status` | `unpaid`/`paid`/`refunded` |
| `status` | `idea`, `selected`, `ordered`, `shipping`, `delivered`, `wrapped`, `given`, `cancelled`, `returned` |
| `store`, `url`, `order_number`, `tracking_url`, `ordered_at`, `expected_delivery_at`, `delivered_at` | order and delivery (dates as `YYYY-MM-DD`) |
| `hiding_place`, `purchased_by`, `wrapped_by`, `photo_id` | logistics |
| `private_note` | **owner only** – `null` is returned to others, and it is not searched for them |
| `split_mode` | `equal` / `manual` – how the amount of a shared gift is divided among recipients |
| `visibility` | `private` (owner only), `shared` (everyone except linked recipients), `selected` (only the owner and `gift_shares`) |

### `gift_recipients`
`gift_id`, `person_id`, `share_amount` (hellers; required when `split_mode = manual`, serves as a splitting weight). Rows of deleted people are intentionally kept (see cascades). **Privacy-sensitive:** they are part of the visibility rule.

### `gift_shares`
`gift_id`, `user_id` – explicit sharing. The only way to make a gift accessible to a user linked to one of the recipients. When `visibility` is switched to `private`, the rows are deleted.

### `gift_status_history`
A record of every gift status change, including creation (`from_status` = `NULL`): `to_status`, `changed_by`, `changed_at`. Available only through a visible gift.

### `year_budgets`
Yearly budget (`year`, `budget`).

### `sync_ops`
Idempotency log for `POST /api/sync/push`: `op_id` (client UUID), `user_id`, `created_at`, `response` (JSON result of the operation). Results `applied` and `conflict` are stored; rejected operations are not. Records older than 30 days are deleted by the hourly cleanup.

## Gift visibility rule (privacy)

The single source is `backend/src/privacy.rs` (CTE `visible_gifts`, parameters `?1` = user, `?2` = their `person_id`). A gift is visible if it is not deleted and:

1. `gifts.owner_id` = the user, or
2. the user is in the gift's `gift_shares`, or
3. `visibility = 'shared'` and the user has no `person_id`, or their person is not in the gift's `gift_recipients`.

The columns the rule depends on, and whose change therefore changes who sees what: `gifts.owner_id`, `gifts.visibility`, `gifts.deleted_at`, `gift_recipients.*`, `gift_shares.*`, `users.person_id`. Masked fields: `people.default_budget`, `event_recipients.budget` (for the user's own person), `gifts.private_note` and `gift_shares` (owner only).

## Migrations – rules

- Existing migrations (`0001_init.sql` …) are **never modified** (SQLx checks the checksum and startup would fail). A schema change = a new file `NNNN_description.sql` with a higher number.
- Migrations run at startup, one transaction per migration; on success it is recorded in `_sqlx_migrations`. A repeated start is a no-op.
- Migrations are forward-only. Going back to an older version of the application is done by restoring a backup from before the update (`docs/backup-restore.en.md`); an older binary refuses a database with a migration it does not know.
- Before deploying a migration that rewrites data, make a backup (`giftkeeper backup --output …`).
- Migrations never insert test data; seeding happens only in tests.
- A backup (`tar.gz`) carries the list of applied migrations; restore refuses a database with a migration this version does not know or that has a different checksum, and a database that fails `PRAGMA integrity_check`.
