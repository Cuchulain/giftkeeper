# GiftKeeper REST API

Base path `/api`. JSON in/out (`Content-Type: application/json`) unless stated otherwise.
This document is the contract between backend (`backend/`) and frontend (`frontend/`).

## Conventions

- **IDs** – UUID strings (lowercase, hyphenated). The client may generate them (UUID v4/v7) for any syncable entity.
- **Money** – integers in minor units (hundredths) of the instance currency (setting `currency`, default CZK, i.e. haléře): `12900` = 129,00 Kč. Never floats. Max `1_000_000_000_00`.
- **Dates** – `"YYYY-MM-DD"`. Recurring day-of-year without a year (birth date with unknown year, name day) – `"--MM-DD"`.
- **Timestamps** – RFC 3339 UTC with milliseconds, e.g. `"2026-12-20T16:00:00.000Z"`.
- **Optional fields** – `null` means “not set”. On PATCH an omitted field is unchanged, `null` clears it.
- **Versioning** – every syncable record has `version` (integer, starts at 1, +1 on every change), `created_at`, `updated_at`. The internal global change sequence `seq` is **never exposed** to clients (it would reveal the number of hidden gift changes); sync uses an opaque cursor instead.
- **Booleans** are JSON booleans (stored as 0/1).

### Errors

```json
{ "error": "validation", "message": "Human readable (English)", "fields": { "title": "required" } }
```

| HTTP | `error` | meaning |
|---|---|---|
| 400 | `bad_request` | malformed JSON / query |
| 401 | `unauthenticated` | no/expired session |
| 403 | `forbidden` / `csrf` | role or ownership missing; CSRF token missing/invalid |
| 404 | `not_found` | not found **or not visible** (hidden gifts are always 404, never 403) |
| 409 | `version_conflict` | body also has `"record"` (current server state) |
| 409 | `conflict` | uniqueness (username, event recipient, setup already done, …) |
| 413 | `too_large` | upload/body too big |
| 422 | `validation` | `fields` maps field → code (`required`, `too_long`, `invalid`, `out_of_range`, `unknown_reference`, `forbidden_field`) |
| 429 | `rate_limited` | login throttled; `Retry-After` header |

### Authentication, sessions, CSRF

- Session cookie `gk_session`: random 256-bit token, `HttpOnly`, `SameSite=Lax`, `Path=/`, `Secure` when `GIFTKEEPER_COOKIE_SECURE=true` (default true; local compose sets false). Server stores only SHA-256 of the token. Sliding expiration (`GIFTKEEPER_SESSION_TTL_DAYS`, default 30).
- Every state-changing request (`POST`, `PUT`, `PATCH`, `DELETE`) except `POST /api/setup` and `POST /api/auth/login` must send header `X-CSRF-Token: <csrf_token>` (token from login/setup/me response, bound to the session). Additionally, when an `Origin` header is present it must match the request host (or `GIFTKEEPER_PUBLIC_URL`), otherwise 403 `csrf`.
- Login throttling: per (client IP, lowercased username) and per IP – after 5 failures in 15 min → 429 with exponential backoff (max 15 min). Client IP comes from the socket, or from `X-Forwarded-For` (right-most untrusted) only when `GIFTKEEPER_TRUST_PROXY=true`.
- Disabled users cannot log in; their sessions are deleted when disabled.

## Public endpoints

### `GET /api/health`
`200 {"status":"ok","version":"0.2.0"}` – checks DB connectivity (`SELECT 1`). Used by the container healthcheck.

### `GET /api/setup`
`{"needs_setup": true, "token_required": false}` – `needs_setup` true only while the `users` table is empty.

### `POST /api/setup`
```json
{ "username": "admin", "display_name": "Jan", "password": "…", "locale": "cs", "setup_token": "optional" }
```
Creates the first admin atomically (fails with 409 `conflict` once any user exists). `setup_token` is required and must match when env `GIFTKEEPER_SETUP_TOKEN` is set. Password ≥ 10 chars, ≤ 256. Username `^[a-zA-Z0-9._-]{3,32}$`. Logs the user in → same response as login.

### `POST /api/auth/login`
`{ "username": "…", "password": "…" }` → `200 { "user": User, "csrf_token": "…" }` + `Set-Cookie`. Wrong credentials → 401 `unauthenticated` (same message for unknown user / wrong password; constant-ish time via dummy hash).

## Authenticated endpoints

### Auth
- `POST /api/auth/logout` → 204, deletes session, clears cookie.
- `GET /api/auth/me` → `{ "user": User, "csrf_token": "…" }` (401 when not logged in).
- `POST /api/auth/password` `{ "current_password", "new_password" }` → 204; invalidates the user's other sessions.
- `PATCH /api/me` `{ "display_name"?, "locale"? }` → `User`.

```ts
type User = {
  id: string; username: string; display_name: string;
  role: "admin" | "member"; person_id: string | null;
  locale: "cs" | "en"; disabled: boolean; created_at: string;
}
```

### Users
- `GET /api/users` (any user) → `UserPublic[]` = `{id, username, display_name, role, person_id, disabled}` – needed for share pickers.
- `POST /api/users` (admin) `{username, display_name, password, role, person_id?, locale?}` → 201 `User`. No public registration exists.
- `PATCH /api/users/:id` (admin) `{display_name?, role?, person_id?, disabled?, password?, locale?}` → `User`. Cannot demote/disable the last active admin (409 `conflict`). Setting `password` invalidates that user's sessions.
- `DELETE /api/users/:id` (admin) → 204. Not self, not last admin. Gifts owned by the deleted user are deleted with them (documented).

### Settings
- `GET /api/settings` → `{ "currency": "CZK", "timezone": "Europe/Prague", "default_locale": "cs", "currencies": ["CZK", "EUR", …] }`
  – `currencies` (read-only) lists the supported ISO 4217 codes: only currencies with two minor digits, because amounts are
  stored in hundredths (CZK, EUR, USD, GBP, CHF, PLN, HUF, SEK, NOK, DKK, RON, CAD, AUD, NZD).
- `PATCH /api/settings` (admin) `{currency?, timezone?, default_locale?}` – partial. `currency` must be one of `currencies`
  (else 422 `invalid`). Changing the currency relabels all amounts; nothing is converted.
- `GET /api/year-budgets` → `[{year, budget}]`; `PUT /api/year-budgets/:year` `{budget}` → `{year, budget}`; `DELETE /api/year-budgets/:year` → 204.

### Event templates
`GET /api/event-templates?year=2026` →
```json
[{ "kind": "yule", "name": "Yule", "icon": "sun-snow", "color": "#b08d3c", "date": "2026-12-21", "recurring": true },
 { "kind": "christmas", "name": "Vánoce", "icon": "tree-pine", "color": "#2f5d50", "date": "2026-12-24", "recurring": true },
 { "kind": "birthday", "icon": "cake", "color": "#7a2e3a", "date": null, "recurring": true, … },
 { "kind": "nameday", "icon": "flower", … }, { "kind": "anniversary", "icon": "heart", … }, { "kind": "custom", "icon": "gift", … }]
```
Yule date = date of the December solstice in `Europe/Prague` computed astronomically (Meeus algorithm); always user-editable on the event. Names are localized by `locale` of the user.

## Syncable entities (REST CRUD)

| entity (sync name) | REST collection |
|---|---|
| `group` | `/api/groups` |
| `person` | `/api/people` |
| `season` | `/api/seasons` |
| `event` | `/api/events` |
| `event_recipient` | `/api/event-recipients` |
| `gift` | `/api/gifts` |

For each collection:
- `GET /api/<col>` → array of live (non-deleted) records visible to the user. Query `include_archived=true` for people/seasons.
- `GET /api/<col>/:id` → record (404 if deleted/invisible).
- `POST /api/<col>` → 201 record. Body = writable fields + optional `id`. If a record with that `id` already exists → 409 `conflict`.
- `PATCH /api/<col>/:id` body `{ "version": 3, ...changed fields }` → 200 record; stale version → 409 `version_conflict` with `record`.
- `DELETE /api/<col>/:id?version=3` → 204 (soft delete: sets `deleted_at`, bumps version and seq). `version` optional for REST; stale → 409.

### Record shapes (server → client)

Common: `id, version, created_at, updated_at` (deleted records only appear in sync `deleted` lists; no `seq`, no `deleted_at`).

```ts
type Group = { name: string; builtin: "family"|"friends"|"other"|null; sort_order: number }

type Person = {
  name: string; nickname: string|null; photo_id: string|null; avatar_color: string|null;
  birth_date: string|null; name_day: string|null; group_id: string|null;
  notes: string|null; interests: string|null; favorite_colors: string|null;
  clothing_size: string|null; shoe_size: string|null;
  default_budget: number|null;   // masked to null for the viewer's own linked person
  archived: boolean; created_by: string|null;
}

type Season = { name: string; year: number; budget: number|null; notes: string|null; archived: boolean; created_by: string|null }

type Event = {
  name: string; kind: "yule"|"christmas"|"birthday"|"nameday"|"anniversary"|"custom";
  date: string; year: number; icon: string; color: string; budget: number|null; notes: string|null;
  recurring: boolean; status: "active"|"completed"|"archived";
  season_id: string|null; person_id: string|null; source_event_id: string|null; created_by: string|null;
}

type EventRecipient = { event_id: string; person_id: string; budget: number|null } // budget masked to null for viewer's own person

type Gift = {
  owner_id: string; title: string; description: string|null; event_id: string|null;
  category: string|null; priority: "low"|"normal"|"high";
  estimated_price: number|null; actual_price: number|null; shipping_cost: number|null; refunded_amount: number|null;
  payment_status: "unpaid"|"paid"|"refunded";
  store: string|null; url: string|null; photo_id: string|null;
  ordered_at: string|null; expected_delivery_at: string|null; delivered_at: string|null;
  order_number: string|null; tracking_url: string|null; hiding_place: string|null;
  private_note: string|null;      // only returned to owner; always null for others
  purchased_by: string|null; wrapped_by: string|null;
  status: "idea"|"selected"|"ordered"|"shipping"|"delivered"|"wrapped"|"given"|"cancelled"|"returned";
  split_mode: "equal"|"manual";
  visibility: "private"|"shared"|"selected";
  recipients: { person_id: string; share_amount: number|null }[];   // ordered by person name
  shared_with: string[];          // user ids (only meaningful for visibility = "selected"); returned to owner only, [] for others
}
```

### Validation (backend, all writes)

- Text: trimmed; `title`/`name` required 1–200 chars; short texts (`nickname`, `category`, `store`, `order_number`, `hiding_place`, `purchased_by`, `wrapped_by`, sizes) ≤ 200; long texts (`description`, `notes`, `interests`, `private_note`, `favorite_colors`) ≤ 10 000.
- URLs (`url`, `tracking_url`): ≤ 2 000 chars, scheme must be `http` or `https`.
- Colors `^#[0-9a-fA-F]{6}$`; `icon` from whitelist: `gift, sun-snow, tree-pine, cake, flower, heart, star, sparkles, snowflake, sun, moon, leaf, party-popper, baby, graduation-cap, calendar-heart`.
- Money ≥ 0 and ≤ 100 000 000 000. `refunded_amount` ≤ effective paid amount (validation error otherwise).
- Dates must be real calendar dates; `year` 1900–2200; event `year` defaults to the year of `date` when omitted.
- References (`group_id`, `season_id`, `event_id`, `person_id`, `photo_id`, recipients, shared_with) must exist and be live → `unknown_reference`.
- `recipients` unique person ids, ≤ 50. With `split_mode = "manual"` every `share_amount` must be non-null.
- Gift: only the owner may change `visibility`, `shared_with`, `private_note` or delete the gift (`forbidden_field` / 403). Any user who can see a gift may edit its other fields.
- The viewer may not set `default_budget` of their own linked person or `budget` of an event recipient that is their own person (`forbidden_field`) – these values are masked for them.
- Unknown fields → 422 `validation` with `forbidden_field`. Server-managed fields (`id` on PATCH, `owner_id`, `version`, `seq`, timestamps, `created_by`) are ignored on input except `version` as precondition.

### Gift extras

- Every change of `status` (create included) appends to `gift_status_history`.
- `GET /api/gifts/:id/history` → `[{ id, from_status, to_status, changed_by, changed_by_name, changed_at }]` (newest first). 404 when the gift is invisible.
- `GET /api/gifts` supports search + filters (all optional, AND-combined):
  - `q` – case-insensitive substring over title, description, store, category, owner-visible private note and recipient person names/nicknames
  - `year`, `season_id`, `event_id` (`none` = no event), `person_id`, `group_id` (via recipients), `status` (comma list), `priority` (comma list), `min_price`, `max_price` (on effective total, see finance), `unpaid=true` (payment_status = unpaid and status not cancelled/returned), `unwrapped=true` (status in selected..delivered), `undelivered=true` (status in ordered, shipping), `ideas=true` (status = idea)
  - `sort` = `title|price|status|priority|created_at|updated_at|event_date|expected_delivery_at`, `order` = `asc|desc` (default `updated_at desc`)
  - Moving a gift between events = `PATCH {event_id}`; all other data stay.

### Event extras

`POST /api/events/:id/clone` `{ "year": 2027, "date": "2027-12-21"?, "name"?: "Yule 2027", "season_id"?: "…" }` → 201 new Event. Copies name/kind/icon/color/budget/notes/recurring and all live recipients with their budgets (new ids), sets `source_event_id`, status `active`. Gifts are **not** copied. Default `date` = same month/day in `year` (for `yule`: that year’s solstice date).

## Read models (all privacy-filtered)

All aggregates are computed **only from gifts visible to the requesting user** (see Privacy). Money semantics: see Finance.

```ts
type Money = { planned: number; committed: number; paid: number; refunded: number; net_paid: number; expected: number }
type BudgetLine = Money & { budget: number|null; remaining: number|null; over_budget: boolean }
```

### `GET /api/dashboard`
```ts
{
  today: string;
  upcoming_events: { event: Event; days_until: number; gifts_total: number; gifts_ready: number;
                     recipients_total: number; recipients_without_gift: number; money: BudgetLine }[]; // active events, date >= today - 1, ordered by date, max 6
  season: { season: Season; money: BudgetLine } | null;   // season of the nearest upcoming event
  year: { year: number; money: BudgetLine };              // current year with year budget
  people_without_gift: { event_id: string; person_id: string }[]; // assigned to an upcoming active event, 0 active gifts there; excludes the viewer's own person
  to_buy: GiftRef[];          // status idea|selected in upcoming active events
  pending_orders: GiftRef[];  // status ordered|shipping
  overdue: GiftRef[];         // ordered|shipping and expected_delivery_at < today
  to_wrap: GiftRef[];         // status delivered
  ready_to_give: GiftRef[];   // status wrapped
  over_budget: { scope: "event"|"season"|"year"|"person"; id: string; event_id?: string; budget: number; expected: number }[];
}
type GiftRef = { id: string; title: string; status: string; event_id: string|null; recipient_ids: string[]; expected_delivery_at: string|null; total: number }
```

### `GET /api/seasons/:id/overview`
```ts
{
  season: Season; events: Event[];            // live events in season ordered by date
  rows: {
    person_id: string; is_self: boolean;      // is_self = viewer's own linked person
    cells: Record<string /*event_id*/, {
      state: "not_assigned" | "no_gifts" | "in_progress" | "done" | "self";
      assigned: boolean; ready: number; total: number; spent: number /*expected, allocated*/; budget: number|null;
      gift_ids: string[];
    }>;
    total: number;                            // Σ allocated expected over the season
  }[];                                        // people assigned to ≥1 event of the season or having a visible gift there; ordered by group sort, name
  totals: Record<string /*event_id*/, BudgetLine>; season_total: BudgetLine;
}
```
`total` counts gifts with status ∉ {cancelled, returned}; `ready` counts `wrapped|given`. State: not in event & no visible gifts → `not_assigned`; assigned & total = 0 → `no_gifts`; ready = total > 0 → `done`; otherwise `in_progress`; viewer’s own person → `self` (counts still only from visible gifts).

### `GET /api/people/:id/summary`
`{ person: Person; by_year: { year: number; gifts: Gift[]; money: Money }[]; no_year: Gift[] /* ideas without event */; total: Money }` – allocated shares for shared gifts.

### `GET /api/stats?year=2026`
```ts
{
  years: { year: number; budget: number|null; money: Money; gift_count: number }[];  // all years with data, ascending (year-over-year comparison)
  by_category: { category: string|null; money: Money; gift_count: number }[];       // for ?year
  by_person: { person_id: string; money: Money; gift_count: number }[];             // allocated, for ?year
  by_status: { status: string; count: number; total: number }[];                    // for ?year
  by_month: { month: string /* YYYY-MM by event date */; money: Money }[];          // for ?year
}
```

### `GET /api/budgets?year=2026`
`{ year: BudgetLine & {year}, seasons: (BudgetLine & {season_id})[], events: (BudgetLine & {event_id; people: (BudgetLine & {person_id})[]})[] }`

## Photos

- `POST /api/photos` – `multipart/form-data`, field `file`; max `GIFTKEEPER_MAX_UPLOAD_MB` (default 10). Accepted: JPEG, PNG, WebP (detected by magic bytes, not by name/Content-Type), max 40 megapixels. Server decodes, applies EXIF orientation, resizes to max 1600 px (and 400 px thumbnail), re-encodes as JPEG → all metadata (EXIF/GPS) is dropped. → 201 `{ id, width, height }`.
- `GET /api/photos/:id?size=thumb|full` → `image/jpeg`, `Cache-Control: private, max-age=86400`, `X-Content-Type-Options: nosniff`. Access: photo used by a person → any user; used by a gift → only if the gift is visible; unreferenced → owner only. Otherwise 404.
- Files live in `$DATA_DIR/photos/` (never under the static dir).

## Sync

Offline-first protocol. The server is authoritative.

### `GET /api/sync/pull?since=<cursor>`
```ts
{
  cursor: string;                          // opaque token, pass as `since` next time
  full: boolean;                           // true when since is absent/empty/invalid: `changes` contains every live visible record
  changes: { group: Group[]; person: Person[]; season: Season[]; event: Event[]; event_recipient: EventRecipient[]; gift: Gift[] };
  deleted: { group: string[]; person: string[]; season: string[]; event: string[]; event_recipient: string[] }; // tombstoned ids with seq > since
  gift_ids: string[];                      // complete manifest of gift ids currently visible to the user
}
```
Gifts have no tombstone list: the client deletes every local gift not present in `gift_ids` (unless it has a pending local create). This also removes gifts that became invisible (re-shared, recipient changed) and never leaks the existence or count of hidden gifts.

**Opaque cursor.** The cursor is the internal `seq` authenticated-encrypted (AEAD, random nonce) with a key held only in server memory (generated at startup). Clients must treat it as an opaque string. An undecryptable cursor (e.g. after a server restart) is treated as absent → full snapshot (`full: true`), which the client applies as a replace (delete local records not in the snapshot unless they have pending ops). This prevents a user from measuring hidden activity by comparing cursor values.

### `POST /api/sync/push`
```ts
// request
{ ops: Op[] }   // max 500, applied in order, each in its own transaction
type Op = {
  op_id: string;                 // client UUID, idempotency key
  entity: "group"|"person"|"season"|"event"|"event_recipient"|"gift";
  id: string;                    // record id (client-generated for create)
  action: "create" | "update" | "delete";
  base_version: number | null;   // version the client edited (null for create)
  base: Record<string, unknown>; // client's value of each changed field before the edit (update only)
  changes: Record<string, unknown>; // new values (create: full writable record; update: changed fields)
}
// response
{ results: OpResult[] }   // the client pulls afterwards to advance its cursor
type OpResult = {
  op_id: string;
  status: "applied" | "duplicate" | "conflict" | "rejected";
  record?: Record;               // current server record after the op (applied / duplicate / conflict)
  conflicts?: { field: string; base: unknown; mine: unknown; theirs: unknown }[];
  error?: { error: string; message: string; fields?: Record<string,string> }; // rejected
}
```
Rules:
- `op_id` already processed by this user → stored result is returned with `status: "duplicate"` (record refreshed). Never applied twice.
- `create` for an id that already exists → treated like an update of that record against `base_version` 1 (so retried creates never duplicate).
- `update` when `base_version == server.version` → applied. Otherwise field-level three-way merge: for each changed field, if `server[field] == base[field]` (nobody else touched it) or `server[field] == changes[field]` → apply; else → conflict for that field. If any field conflicts, **nothing** from the op is applied and the result is `conflict` with the list; the client asks the user and sends a new op with `base_version = record.version`, `base` = server values.
- `delete` of an already deleted record → `applied` (idempotent). `delete` with stale `base_version` where the server changed afterwards → `conflict` (fields list empty) so the user decides.
- Invisible gift (or not owner for delete) → `rejected` with `not_found`/`forbidden`.
- Recipients and shared_with are compared as whole values (fields `recipients`, `shared_with`).

## Export / import / backup

- `GET /api/export/gifts.csv?<gift filters>` – `text/csv; charset=utf-8` with BOM, `;` separator (Czech Excel), columns: title, status, event, date, recipients, category, priority, estimated, actual, shipping, refunded, payment_status, store, url, order_number, expected_delivery_at, delivered_at, hiding_place. Money formatted `1234,50`. Visible gifts only. Cells starting with `= + - @` are prefixed with `'` (CSV injection).
- `GET /api/export/data.json` – `{ format: "giftkeeper-export", version: 1, exported_at, groups, people, seasons, events, event_recipients, gifts, year_budgets }` (visible data only; private_note only for own gifts).
- `POST /api/import/data.json` – body is an export document. Upsert by id: missing records are created (gifts get the importer as owner), existing records are updated only when the import’s `updated_at` is newer and the importer may edit them. → `{ created: n, updated: n, skipped: n }`.
- `GET /api/admin/backup` (admin) – `application/gzip` tar: `manifest.json`, `giftkeeper.db` (consistent snapshot via `VACUUM INTO`), `photos/*`.
- `POST /api/admin/restore` (admin, multipart `file`) – validates the archive (manifest, SQLite integrity_check, schema version) and stages it as `$DATA_DIR/restore/pending.tar.gz`; it is applied on next start (container restart). `→ 202 { "staged": true }`.
- CLI (inside the container): `giftkeeper backup --output /data/backups/x.tar.gz`, `giftkeeper restore <file>` (server must be stopped), `giftkeeper serve` (default).

## Privacy (normative)

A gift `g` is **visible** to user `u` iff `g.deleted_at IS NULL` and:
1. `g.owner_id = u.id`, or
2. `u.id ∈ gift_shares(g)` (explicit share), or
3. `g.visibility = 'shared'` **and** `u.person_id` is NULL or not among `g`’s recipients.

Equivalently: a user linked to a recipient never sees the gift through general sharing – only as owner or via explicit share. Role `admin` grants nothing here. All gift-derived output (lists, search, dashboard, overview, stats, budgets, photos, history, CSV/JSON export, sync pull manifest, alerts) must be built from the visible set via one shared SQL fragment in `backend/src/privacy.rs`. Masked fields for the viewer’s own person: `person.default_budget`, `event_recipient.budget`.

## Finance (normative)

Per gift (amounts in haléře, nulls as 0):
- `price = actual_price ?? estimated_price ?? 0`, `total = price + shipping_cost`
- `planned = total` if status ∈ {idea, selected} else 0
- `committed = total` if status ∈ {ordered, shipping, delivered, wrapped, given} else 0
- `paid = total` if payment_status ∈ {paid, refunded} else 0
- `refunded = refunded_amount ?? 0`
- `net_paid = paid − refunded`
- `expected = planned + committed` for active statuses; `= net_paid` for cancelled/returned (only money really gone counts)
- Budget line: `remaining = budget − Σ expected`, `over_budget = Σ expected > budget`.
- Shared gifts count once in event/season/year totals. Per-person allocation of any amount uses weights (`equal` → 1 each, `manual` → `share_amount`), largest-remainder rounding in integers, ties by recipient order; allocated parts always sum to the original amount. All-zero manual weights fall back to equal.
- Ideas without event are excluded from event/season/year totals. A gift belongs to the year of its event.

## Clarifications (backend implementation decisions)

Gaps in the contract resolved conservatively by the backend; the frontend can rely on them.

- `POST /api/setup` answers `200` (same body as login), not `201`.
- `PATCH` without `version` applies the change to the current record (no precondition); with a stale `version` → `409 version_conflict`. A `PATCH` that changes nothing does not bump `version`/`seq`.
- Gift owner-only fields (`visibility`, `shared_with`, `private_note`) sent by a non-owner: `403 forbidden` with `fields`. Sending the value the viewer already sees (`private_note: null`, `shared_with: []`, the current `visibility`) is a silent no-op, never a clear. Own-person budgets (`default_budget`, event recipient `budget`) behave the same: `null` is a no-op, a number is `422 forbidden_field`.
- `visibility = "private"` (or switching to it) means `shared_with = []`. `shared_with` is honoured for `shared` and `selected`; for a user linked to a recipient it is the only way to reveal the gift.
- A non-owner cannot edit a gift into invisibility for themselves (e.g. adding their own person as recipient) → `422 validation` on `recipients`, nothing applied.
- Deleting a person keeps their `gift_recipients` rows (a user linked to that person must not suddenly see the gift) but removes them from the `recipients` output; affected gifts get `version`/`seq` bumps. Deleting an event detaches its gifts (`event_id = null`) and tombstones its recipients; deleting a season/group nulls `season_id`/`group_id` on events/people (all with version + seq bump). Deleting a user hard-deletes the gifts they own.
- Changing `users.person_id` bumps `seq` (not `version`) of all gifts and of the affected people/event recipients so clients re-pull visibility and masked budgets.
- Event `person_id` and `source_event_id` are writable; `POST /api/events/:id/clone` also copies `person_id`; its default `name` replaces the source year by the new year; `season_id` is **not** copied unless given. Recipients are copied with their real budgets.
- `BudgetLine` for a person within an event uses the recipient `budget`, else the person's `default_budget` (both masked for the viewer's own person).
- Dashboard: "upcoming" = the ≤ 6 events of `upcoming_events`; `to_buy` is limited to them; `pending_orders`, `overdue`, `to_wrap`, `ready_to_give` cover visible gifts without an event or in an `active` event. `recipients_without_gift` and `people_without_gift` exclude the viewer's own person. `gift_count` in stats counts gifts with status ∉ {cancelled, returned}.
- Sync push: `op_id` must be a UUID; results `applied` and `conflict` are stored (replay → `duplicate`), `rejected` is not. A `create` for an existing live id merges against `base_version = 1` with an empty base; for a deleted/invisible id it is `rejected` `conflict`. `update` of a deleted record → `rejected` `not_found`. `delete` of a missing or deleted record → `applied`. More than 500 ops → `422`.
- Login throttling uses the documented threshold (5 failures / 15 min) for both keys; the lock is `min(15 min, 30 s · 2^(failures − 5))`; a successful login clears only the (IP, username) counter.
- Restore: the uploaded archive is validated (manifest, `integrity_check`, known migrations with equal checksums) before it is staged; on start the previous database and photo directory are kept as `giftkeeper.db.pre-restore-<ts>` / `photos.pre-restore-<ts>`. A staged archive that fails at startup is renamed `restore/pending.failed-<ts>.tar.gz` and the server starts with the existing data.
- `GET /api/gifts` sorting: `title` uses Czech collation; `event_date` and `expected_delivery_at` put gifts without a value last in both directions; unknown `sort`/`order` values → `400`.
