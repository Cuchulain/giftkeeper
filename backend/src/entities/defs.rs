//! Field descriptors of the syncable entities. Column names double as JSON field names;
//! every SQL identifier used by the engine comes from these static tables.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Short text, max chars.
    Text(usize),
    /// Long text (≤ 10 000 chars).
    Long,
    Url,
    Color,
    Icon,
    /// Non-negative minor units, ≤ 100 000 000 000.
    Money,
    /// `YYYY-MM-DD`.
    Date,
    /// `YYYY-MM-DD` or `--MM-DD`.
    BirthDate,
    /// `--MM-DD`.
    DayOfYear,
    Int(i64, i64),
    Bool,
    Enum(&'static [&'static str]),
    /// Reference to a live row of the given table.
    Ref(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Def {
    None,
    Str(&'static str),
    Int(i64),
    Bool(bool),
}

#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub name: &'static str,
    pub kind: Kind,
    /// Must be present and non-null on create.
    pub required: bool,
    pub default: Def,
    /// Output only; ignored on input.
    pub readonly: bool,
    /// Writable on create only.
    pub create_only: bool,
}

impl Field {
    const fn new(name: &'static str, kind: Kind) -> Field {
        Field {
            name,
            kind,
            required: false,
            default: Def::None,
            readonly: false,
            create_only: false,
        }
    }
    const fn req(mut self) -> Field {
        self.required = true;
        self
    }
    const fn def(mut self, d: Def) -> Field {
        self.default = d;
        self
    }
    const fn ro(mut self) -> Field {
        self.readonly = true;
        self
    }
    const fn once(mut self) -> Field {
        self.create_only = true;
        self
    }
    /// Can the stored value be NULL?
    pub fn nullable(&self) -> bool {
        !self.required && self.default == Def::None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntityKind {
    Group,
    Person,
    Season,
    Event,
    EventRecipient,
    Gift,
}

#[derive(Debug)]
pub struct EntityDef {
    /// Sync name.
    pub name: &'static str,
    pub table: &'static str,
    pub kind: EntityKind,
    pub fields: &'static [Field],
    /// Column filled with the creating user's id, if any.
    pub creator_col: Option<&'static str>,
}

impl EntityDef {
    pub fn field(&self, name: &str) -> Option<&'static Field> {
        self.fields.iter().find(|f| f.name == name)
    }
}

pub const ICONS: &[&str] = &[
    "gift",
    "sun-snow",
    "tree-pine",
    "cake",
    "flower",
    "heart",
    "star",
    "sparkles",
    "snowflake",
    "sun",
    "moon",
    "leaf",
    "party-popper",
    "baby",
    "graduation-cap",
    "calendar-heart",
];

pub const EVENT_KINDS: &[&str] = &[
    "yule",
    "christmas",
    "birthday",
    "nameday",
    "anniversary",
    "custom",
];
pub const EVENT_STATUSES: &[&str] = &["active", "completed", "archived"];
pub const GIFT_STATUSES: &[&str] = &[
    "idea",
    "selected",
    "ordered",
    "shipping",
    "delivered",
    "wrapped",
    "given",
    "cancelled",
    "returned",
];
pub const PRIORITIES: &[&str] = &["low", "normal", "high"];
pub const PAYMENT_STATUSES: &[&str] = &["unpaid", "paid", "refunded"];
pub const SPLIT_MODES: &[&str] = &["equal", "manual"];
pub const VISIBILITIES: &[&str] = &["private", "shared", "selected"];

pub const MAX_MONEY: i64 = 100_000_000_000;

use Def as D;
use Kind::*;

pub static GROUP: EntityDef = EntityDef {
    name: "group",
    table: "groups",
    kind: EntityKind::Group,
    creator_col: None,
    fields: &[
        Field::new("name", Text(200)).req(),
        Field::new("builtin", Enum(&["family", "friends", "other"])).ro(),
        Field::new("sort_order", Int(0, 1_000_000)).def(D::Int(0)),
    ],
};

pub static PERSON: EntityDef = EntityDef {
    name: "person",
    table: "people",
    kind: EntityKind::Person,
    creator_col: Some("created_by"),
    fields: &[
        Field::new("name", Text(200)).req(),
        Field::new("nickname", Text(200)),
        Field::new("photo_id", Ref("photos")),
        Field::new("avatar_color", Color),
        Field::new("birth_date", BirthDate),
        Field::new("name_day", DayOfYear),
        Field::new("group_id", Ref("groups")),
        Field::new("notes", Long),
        Field::new("interests", Long),
        Field::new("favorite_colors", Long),
        Field::new("clothing_size", Text(200)),
        Field::new("shoe_size", Text(200)),
        Field::new("default_budget", Money),
        Field::new("archived", Bool).def(D::Bool(false)),
        Field::new("created_by", Ref("users")).ro(),
    ],
};

pub static SEASON: EntityDef = EntityDef {
    name: "season",
    table: "seasons",
    kind: EntityKind::Season,
    creator_col: Some("created_by"),
    fields: &[
        Field::new("name", Text(200)).req(),
        Field::new("year", Int(1900, 2200)).req(),
        Field::new("budget", Money),
        Field::new("notes", Long),
        Field::new("archived", Bool).def(D::Bool(false)),
        Field::new("created_by", Ref("users")).ro(),
    ],
};

pub static EVENT: EntityDef = EntityDef {
    name: "event",
    table: "events",
    kind: EntityKind::Event,
    creator_col: Some("created_by"),
    fields: &[
        Field::new("name", Text(200)).req(),
        Field::new("kind", Enum(EVENT_KINDS)).def(D::Str("custom")),
        Field::new("date", Date).req(),
        Field::new("year", Int(1900, 2200)).req(),
        Field::new("icon", Icon).def(D::Str("gift")),
        Field::new("color", Color).def(D::Str("#2f5d50")),
        Field::new("budget", Money),
        Field::new("notes", Long),
        Field::new("recurring", Bool).def(D::Bool(false)),
        Field::new("status", Enum(EVENT_STATUSES)).def(D::Str("active")),
        Field::new("season_id", Ref("seasons")),
        Field::new("person_id", Ref("people")),
        Field::new("source_event_id", Ref("events")),
        Field::new("created_by", Ref("users")).ro(),
    ],
};

pub static EVENT_RECIPIENT: EntityDef = EntityDef {
    name: "event_recipient",
    table: "event_recipients",
    kind: EntityKind::EventRecipient,
    creator_col: None,
    fields: &[
        Field::new("event_id", Ref("events")).req().once(),
        Field::new("person_id", Ref("people")).req().once(),
        Field::new("budget", Money),
    ],
};

pub static GIFT: EntityDef = EntityDef {
    name: "gift",
    table: "gifts",
    kind: EntityKind::Gift,
    creator_col: Some("owner_id"),
    fields: &[
        Field::new("owner_id", Ref("users")).ro(),
        Field::new("title", Text(200)).req(),
        Field::new("description", Long),
        Field::new("event_id", Ref("events")),
        Field::new("category", Text(200)),
        Field::new("priority", Enum(PRIORITIES)).def(D::Str("normal")),
        Field::new("estimated_price", Money),
        Field::new("actual_price", Money),
        Field::new("shipping_cost", Money),
        Field::new("refunded_amount", Money),
        Field::new("payment_status", Enum(PAYMENT_STATUSES)).def(D::Str("unpaid")),
        Field::new("store", Text(200)),
        Field::new("url", Url),
        Field::new("photo_id", Ref("photos")),
        Field::new("ordered_at", Date),
        Field::new("expected_delivery_at", Date),
        Field::new("delivered_at", Date),
        Field::new("order_number", Text(200)),
        Field::new("tracking_url", Url),
        Field::new("hiding_place", Text(200)),
        Field::new("private_note", Long),
        Field::new("purchased_by", Text(200)),
        Field::new("wrapped_by", Text(200)),
        Field::new("status", Enum(GIFT_STATUSES)).def(D::Str("idea")),
        Field::new("split_mode", Enum(SPLIT_MODES)).def(D::Str("equal")),
        Field::new("visibility", Enum(VISIBILITIES)).def(D::Str("shared")),
    ],
};

pub static ALL: [&EntityDef; 6] = [&GROUP, &PERSON, &SEASON, &EVENT, &EVENT_RECIPIENT, &GIFT];

pub fn by_name(name: &str) -> Option<&'static EntityDef> {
    ALL.iter().copied().find(|d| d.name == name)
}

/// Gift fields only the owner may change.
pub const GIFT_OWNER_ONLY: &[&str] = &["visibility", "shared_with", "private_note"];
