-- GiftKeeper initial schema.
-- Conventions:
--   * ids are client-generatable UUID strings (lowercase, hyphenated)
--   * money columns are INTEGER minor units (CZK haléře); never REAL
--   * dates are TEXT 'YYYY-MM-DD'; timestamps TEXT RFC 3339 UTC ('2026-12-20T16:00:00.000Z')
--   * syncable tables carry version (optimistic concurrency, starts at 1),
--     seq (global change sequence from change_counter) and deleted_at (soft delete / tombstone)

CREATE TABLE change_counter (
    id  INTEGER PRIMARY KEY CHECK (id = 1),
    seq INTEGER NOT NULL
);
INSERT INTO change_counter (id, seq) VALUES (1, 0);

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL -- JSON encoded value
);
INSERT INTO settings (key, value) VALUES
    ('currency', '"CZK"'),
    ('timezone', '"Europe/Prague"'),
    ('default_locale', '"cs"');

CREATE TABLE users (
    id            TEXT PRIMARY KEY,
    username      TEXT NOT NULL COLLATE NOCASE UNIQUE,
    display_name  TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    role          TEXT NOT NULL CHECK (role IN ('admin', 'member')),
    person_id     TEXT REFERENCES people (id) ON DELETE SET NULL,
    locale        TEXT NOT NULL DEFAULT 'cs' CHECK (locale IN ('cs', 'en')),
    disabled      INTEGER NOT NULL DEFAULT 0 CHECK (disabled IN (0, 1)),
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL
);
CREATE UNIQUE INDEX users_person_unique ON users (person_id) WHERE person_id IS NOT NULL;

CREATE TABLE sessions (
    token_hash   TEXT PRIMARY KEY, -- hex SHA-256 of the random session token; the token itself is never stored
    user_id      TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    csrf_token   TEXT NOT NULL,
    created_at   TEXT NOT NULL,
    last_seen_at TEXT NOT NULL,
    expires_at   TEXT NOT NULL
);
CREATE INDEX sessions_user ON sessions (user_id);
CREATE INDEX sessions_expires ON sessions (expires_at);

CREATE TABLE photos (
    id           TEXT PRIMARY KEY,
    owner_id     TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    content_type TEXT NOT NULL CHECK (content_type IN ('image/jpeg')),
    width        INTEGER NOT NULL,
    height       INTEGER NOT NULL,
    byte_size    INTEGER NOT NULL,
    created_at   TEXT NOT NULL
);

CREATE TABLE groups (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    builtin      TEXT CHECK (builtin IN ('family', 'friends', 'other')), -- localized label key for default groups
    sort_order   INTEGER NOT NULL DEFAULT 0,
    version      INTEGER NOT NULL DEFAULT 1,
    seq          INTEGER NOT NULL DEFAULT 0,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL,
    deleted_at   TEXT
);
INSERT INTO groups (id, name, builtin, sort_order, created_at, updated_at) VALUES
    ('00000000-0000-4000-8000-000000000001', 'Rodina',  'family',  1, '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z'),
    ('00000000-0000-4000-8000-000000000002', 'Přátelé', 'friends', 2, '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z'),
    ('00000000-0000-4000-8000-000000000003', 'Ostatní', 'other',   3, '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z');

CREATE TABLE people (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    nickname        TEXT,
    photo_id        TEXT REFERENCES photos (id) ON DELETE SET NULL,
    avatar_color    TEXT,              -- '#rrggbb' used for initials avatar when no photo
    birth_date      TEXT,              -- 'YYYY-MM-DD' or '--MM-DD' when year unknown
    name_day        TEXT,              -- '--MM-DD'
    group_id        TEXT REFERENCES groups (id) ON DELETE SET NULL,
    notes           TEXT,
    interests       TEXT,
    favorite_colors TEXT,
    clothing_size   TEXT,
    shoe_size       TEXT,
    default_budget  INTEGER CHECK (default_budget IS NULL OR default_budget >= 0),
    archived        INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    created_by      TEXT REFERENCES users (id) ON DELETE SET NULL,
    version         INTEGER NOT NULL DEFAULT 1,
    seq             INTEGER NOT NULL DEFAULT 0,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL,
    deleted_at      TEXT
);
CREATE INDEX people_seq ON people (seq);

CREATE TABLE seasons (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    year       INTEGER NOT NULL CHECK (year BETWEEN 1900 AND 2200),
    budget     INTEGER CHECK (budget IS NULL OR budget >= 0),
    notes      TEXT,
    archived   INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    created_by TEXT REFERENCES users (id) ON DELETE SET NULL,
    version    INTEGER NOT NULL DEFAULT 1,
    seq        INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);
CREATE INDEX seasons_seq ON seasons (seq);

CREATE TABLE events (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    kind            TEXT NOT NULL CHECK (kind IN ('yule', 'christmas', 'birthday', 'nameday', 'anniversary', 'custom')),
    date            TEXT NOT NULL,     -- 'YYYY-MM-DD'
    year            INTEGER NOT NULL CHECK (year BETWEEN 1900 AND 2200),
    icon            TEXT NOT NULL DEFAULT 'gift', -- lucide icon name from a whitelist
    color           TEXT NOT NULL DEFAULT '#2f5d50', -- '#rrggbb'
    budget          INTEGER CHECK (budget IS NULL OR budget >= 0),
    notes           TEXT,
    recurring       INTEGER NOT NULL DEFAULT 0 CHECK (recurring IN (0, 1)),
    status          TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'completed', 'archived')),
    season_id       TEXT REFERENCES seasons (id) ON DELETE SET NULL,
    person_id       TEXT REFERENCES people (id) ON DELETE SET NULL, -- optional person the event is about (birthday, name day)
    source_event_id TEXT REFERENCES events (id) ON DELETE SET NULL, -- event this one was cloned from
    created_by      TEXT REFERENCES users (id) ON DELETE SET NULL,
    version         INTEGER NOT NULL DEFAULT 1,
    seq             INTEGER NOT NULL DEFAULT 0,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL,
    deleted_at      TEXT
);
CREATE INDEX events_seq ON events (seq);
CREATE INDEX events_season ON events (season_id);
CREATE INDEX events_year ON events (year);

CREATE TABLE event_recipients (
    id         TEXT PRIMARY KEY,
    event_id   TEXT NOT NULL REFERENCES events (id) ON DELETE CASCADE,
    person_id  TEXT NOT NULL REFERENCES people (id) ON DELETE CASCADE,
    budget     INTEGER CHECK (budget IS NULL OR budget >= 0),
    version    INTEGER NOT NULL DEFAULT 1,
    seq        INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);
CREATE UNIQUE INDEX event_recipients_unique ON event_recipients (event_id, person_id) WHERE deleted_at IS NULL;
CREATE INDEX event_recipients_seq ON event_recipients (seq);

CREATE TABLE gifts (
    id                   TEXT PRIMARY KEY,
    owner_id             TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    title                TEXT NOT NULL,
    description          TEXT,
    event_id             TEXT REFERENCES events (id) ON DELETE SET NULL,
    category             TEXT,
    priority             TEXT NOT NULL DEFAULT 'normal' CHECK (priority IN ('low', 'normal', 'high')),
    estimated_price      INTEGER CHECK (estimated_price IS NULL OR estimated_price >= 0),
    actual_price         INTEGER CHECK (actual_price IS NULL OR actual_price >= 0),
    shipping_cost        INTEGER CHECK (shipping_cost IS NULL OR shipping_cost >= 0),
    refunded_amount      INTEGER CHECK (refunded_amount IS NULL OR refunded_amount >= 0),
    payment_status       TEXT NOT NULL DEFAULT 'unpaid' CHECK (payment_status IN ('unpaid', 'paid', 'refunded')),
    store                TEXT,
    url                  TEXT,
    photo_id             TEXT REFERENCES photos (id) ON DELETE SET NULL,
    ordered_at           TEXT,
    expected_delivery_at TEXT,
    delivered_at         TEXT,
    order_number         TEXT,
    tracking_url         TEXT,
    hiding_place         TEXT,
    private_note         TEXT,          -- visible to owner only
    purchased_by         TEXT,
    wrapped_by           TEXT,
    status               TEXT NOT NULL DEFAULT 'idea' CHECK (status IN (
                             'idea', 'selected', 'ordered', 'shipping', 'delivered',
                             'wrapped', 'given', 'cancelled', 'returned')),
    split_mode           TEXT NOT NULL DEFAULT 'equal' CHECK (split_mode IN ('equal', 'manual')),
    visibility           TEXT NOT NULL DEFAULT 'shared' CHECK (visibility IN ('private', 'shared', 'selected')),
    version              INTEGER NOT NULL DEFAULT 1,
    seq                  INTEGER NOT NULL DEFAULT 0,
    created_at           TEXT NOT NULL,
    updated_at           TEXT NOT NULL,
    deleted_at           TEXT
);
CREATE INDEX gifts_seq ON gifts (seq);
CREATE INDEX gifts_event ON gifts (event_id);
CREATE INDEX gifts_owner ON gifts (owner_id);

-- Recipients of a gift (shared gifts have several). share_amount is used when gifts.split_mode = 'manual'.
CREATE TABLE gift_recipients (
    gift_id      TEXT NOT NULL REFERENCES gifts (id) ON DELETE CASCADE,
    person_id    TEXT NOT NULL REFERENCES people (id) ON DELETE CASCADE,
    share_amount INTEGER CHECK (share_amount IS NULL OR share_amount >= 0),
    PRIMARY KEY (gift_id, person_id)
);
CREATE INDEX gift_recipients_person ON gift_recipients (person_id);

-- Users a gift is explicitly shared with (gifts.visibility = 'selected').
-- An entry here is also the only way to reveal a gift to a user linked to one of its recipients.
CREATE TABLE gift_shares (
    gift_id TEXT NOT NULL REFERENCES gifts (id) ON DELETE CASCADE,
    user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    PRIMARY KEY (gift_id, user_id)
);
CREATE INDEX gift_shares_user ON gift_shares (user_id);

CREATE TABLE gift_status_history (
    id          TEXT PRIMARY KEY,
    gift_id     TEXT NOT NULL REFERENCES gifts (id) ON DELETE CASCADE,
    from_status TEXT,
    to_status   TEXT NOT NULL,
    changed_by  TEXT REFERENCES users (id) ON DELETE SET NULL,
    changed_at  TEXT NOT NULL
);
CREATE INDEX gift_status_history_gift ON gift_status_history (gift_id, changed_at);

CREATE TABLE year_budgets (
    year       INTEGER PRIMARY KEY CHECK (year BETWEEN 1900 AND 2200),
    budget     INTEGER NOT NULL CHECK (budget >= 0),
    updated_at TEXT NOT NULL
);

-- Idempotency log for sync push operations.
CREATE TABLE sync_ops (
    op_id      TEXT PRIMARY KEY,
    user_id    TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at TEXT NOT NULL,
    response   TEXT NOT NULL -- JSON of the per-op result returned to the client
);
CREATE INDEX sync_ops_created ON sync_ops (created_at);
