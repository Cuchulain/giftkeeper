// Types mirroring docs/api.md. Money is always an integer number of haléře.

export type Locale = 'cs' | 'en';
export type Role = 'admin' | 'member';

export interface User {
  id: string;
  username: string;
  display_name: string;
  role: Role;
  person_id: string | null;
  locale: Locale;
  disabled: boolean;
  created_at: string;
}

export interface UserPublic {
  id: string;
  username: string;
  display_name: string;
  role: Role;
  person_id: string | null;
  disabled: boolean;
}

export interface Settings {
  currency: string;
  timezone: string;
  default_locale: Locale;
  /** Supported instance currencies (read-only). */
  currencies: string[];
}

export interface YearBudget {
  year: number;
  budget: number;
}

export type EventKind = 'yule' | 'christmas' | 'birthday' | 'nameday' | 'anniversary' | 'custom';
export type EventStatus = 'active' | 'completed' | 'archived';
export type GiftStatus =
  | 'idea'
  | 'selected'
  | 'ordered'
  | 'shipping'
  | 'delivered'
  | 'wrapped'
  | 'given'
  | 'cancelled'
  | 'returned';
export type Priority = 'low' | 'normal' | 'high';
export type PaymentStatus = 'unpaid' | 'paid' | 'refunded';
export type SplitMode = 'equal' | 'manual';
export type Visibility = 'private' | 'shared' | 'selected';

export const GIFT_STATUSES: readonly GiftStatus[] = [
  'idea',
  'selected',
  'ordered',
  'shipping',
  'delivered',
  'wrapped',
  'given',
  'cancelled',
  'returned'
];
export const EVENT_KINDS: readonly EventKind[] = ['yule', 'christmas', 'birthday', 'nameday', 'anniversary', 'custom'];
export const PRIORITIES: readonly Priority[] = ['low', 'normal', 'high'];
export const PAYMENT_STATUSES: readonly PaymentStatus[] = ['unpaid', 'paid', 'refunded'];
export const VISIBILITIES: readonly Visibility[] = ['private', 'shared', 'selected'];
export const EVENT_ICONS = [
  'gift',
  'sun-snow',
  'tree-pine',
  'cake',
  'flower',
  'heart',
  'star',
  'sparkles',
  'snowflake',
  'sun',
  'moon',
  'leaf',
  'party-popper',
  'baby',
  'graduation-cap',
  'calendar-heart'
] as const;
export type EventIcon = (typeof EVENT_ICONS)[number];

export interface RecordBase {
  id: string;
  version: number;
  created_at: string;
  updated_at: string;
}

export interface Group extends RecordBase {
  name: string;
  builtin: 'family' | 'friends' | 'other' | null;
  sort_order: number;
}

export interface Person extends RecordBase {
  name: string;
  nickname: string | null;
  photo_id: string | null;
  avatar_color: string | null;
  birth_date: string | null;
  name_day: string | null;
  group_id: string | null;
  notes: string | null;
  interests: string | null;
  favorite_colors: string | null;
  clothing_size: string | null;
  shoe_size: string | null;
  default_budget: number | null;
  archived: boolean;
  created_by: string | null;
}

export interface Season extends RecordBase {
  name: string;
  year: number;
  budget: number | null;
  notes: string | null;
  archived: boolean;
  created_by: string | null;
}

export interface GiftEvent extends RecordBase {
  name: string;
  kind: EventKind;
  date: string;
  year: number;
  icon: string;
  color: string;
  budget: number | null;
  notes: string | null;
  recurring: boolean;
  status: EventStatus;
  season_id: string | null;
  person_id: string | null;
  source_event_id: string | null;
  created_by: string | null;
}

export interface EventRecipient extends RecordBase {
  event_id: string;
  person_id: string;
  budget: number | null;
}

export interface GiftRecipient {
  person_id: string;
  share_amount: number | null;
}

export interface Gift extends RecordBase {
  owner_id: string;
  title: string;
  description: string | null;
  event_id: string | null;
  category: string | null;
  priority: Priority;
  estimated_price: number | null;
  actual_price: number | null;
  shipping_cost: number | null;
  refunded_amount: number | null;
  payment_status: PaymentStatus;
  store: string | null;
  url: string | null;
  photo_id: string | null;
  ordered_at: string | null;
  expected_delivery_at: string | null;
  delivered_at: string | null;
  order_number: string | null;
  tracking_url: string | null;
  hiding_place: string | null;
  private_note: string | null;
  purchased_by: string | null;
  wrapped_by: string | null;
  status: GiftStatus;
  split_mode: SplitMode;
  visibility: Visibility;
  recipients: GiftRecipient[];
  shared_with: string[];
}

export type EntityName = 'group' | 'person' | 'season' | 'event' | 'event_recipient' | 'gift';
export const ENTITY_NAMES: readonly EntityName[] = ['group', 'person', 'season', 'event', 'event_recipient', 'gift'];

export interface EntityMap {
  group: Group;
  person: Person;
  season: Season;
  event: GiftEvent;
  event_recipient: EventRecipient;
  gift: Gift;
}

/** REST collection per entity. */
export const ENTITY_PATH: Record<EntityName, string> = {
  group: '/groups',
  person: '/people',
  season: '/seasons',
  event: '/events',
  event_recipient: '/event-recipients',
  gift: '/gifts'
};

// ---------- Event templates ----------
export interface EventTemplate {
  kind: EventKind;
  name?: string;
  icon: string;
  color: string;
  date: string | null;
  recurring: boolean;
}

// ---------- Money / read models ----------
export interface Money {
  planned: number;
  committed: number;
  paid: number;
  refunded: number;
  net_paid: number;
  expected: number;
}
export interface BudgetLine extends Money {
  budget: number | null;
  remaining: number | null;
  over_budget: boolean;
}

export interface GiftRef {
  id: string;
  title: string;
  status: GiftStatus;
  event_id: string | null;
  recipient_ids: string[];
  expected_delivery_at: string | null;
  total: number;
}

export interface UpcomingEvent {
  event: GiftEvent;
  days_until: number;
  gifts_total: number;
  gifts_ready: number;
  recipients_total: number;
  recipients_without_gift: number;
  money: BudgetLine;
}

export interface OverBudgetItem {
  scope: 'event' | 'season' | 'year' | 'person';
  id: string;
  event_id?: string;
  budget: number;
  expected: number;
}

export interface Dashboard {
  today: string;
  upcoming_events: UpcomingEvent[];
  season: { season: Season; money: BudgetLine } | null;
  year: { year: number; money: BudgetLine };
  people_without_gift: { event_id: string; person_id: string }[];
  to_buy: GiftRef[];
  pending_orders: GiftRef[];
  overdue: GiftRef[];
  to_wrap: GiftRef[];
  ready_to_give: GiftRef[];
  over_budget: OverBudgetItem[];
}

export type CellState = 'not_assigned' | 'no_gifts' | 'in_progress' | 'done' | 'self';
export interface OverviewCell {
  state: CellState;
  assigned: boolean;
  ready: number;
  total: number;
  spent: number;
  budget: number | null;
  gift_ids: string[];
}
export interface SeasonOverview {
  season: Season;
  events: GiftEvent[];
  rows: { person_id: string; is_self: boolean; cells: Record<string, OverviewCell>; total: number }[];
  totals: Record<string, BudgetLine>;
  season_total: BudgetLine;
}

export interface PersonSummary {
  person: Person;
  by_year: { year: number; gifts: Gift[]; money: Money }[];
  no_year: Gift[];
  total: Money;
}

export interface Stats {
  years: { year: number; budget: number | null; money: Money; gift_count: number }[];
  by_category: { category: string | null; money: Money; gift_count: number }[];
  by_person: { person_id: string; money: Money; gift_count: number }[];
  by_status: { status: string; count: number; total: number }[];
  by_month: { month: string; money: Money }[];
}

export interface Budgets {
  year: BudgetLine & { year: number };
  seasons: (BudgetLine & { season_id: string })[];
  events: (BudgetLine & { event_id: string; people: (BudgetLine & { person_id: string })[] })[];
}

export interface GiftHistoryEntry {
  id: string;
  from_status: GiftStatus | null;
  to_status: GiftStatus;
  changed_by: string | null;
  changed_by_name: string | null;
  changed_at: string;
}

// ---------- Sync ----------
export type SyncChanges = { [K in EntityName]: EntityMap[K][] };
export type SyncDeleted = { [K in Exclude<EntityName, 'gift'>]: string[] };

export interface PullResponse {
  /** Opaque token: stored as-is and sent back verbatim as `since`. */
  cursor: string;
  full: boolean;
  changes: SyncChanges;
  deleted: SyncDeleted;
  gift_ids: string[];
}

export type OpAction = 'create' | 'update' | 'delete';
export interface Op {
  op_id: string;
  entity: EntityName;
  id: string;
  action: OpAction;
  base_version: number | null;
  base: Record<string, unknown>;
  changes: Record<string, unknown>;
}

export interface FieldConflict {
  field: string;
  base: unknown;
  mine: unknown;
  theirs: unknown;
}

export interface ApiErrorBody {
  error: string;
  message: string;
  fields?: Record<string, string>;
  record?: unknown;
}

export interface OpResult {
  op_id: string;
  status: 'applied' | 'duplicate' | 'conflict' | 'rejected';
  record?: Record<string, unknown>;
  conflicts?: FieldConflict[];
  error?: ApiErrorBody;
}

export interface PushResponse {
  results: OpResult[];
}

/** Outbox entry persisted in IndexedDB (auto-increment key `n` keeps the order). */
export interface OutboxEntry extends Op {
  n?: number; // IndexedDB auto key
  created_at: number; // epoch ms
  attempts: number;
  /** Set when the server reported a conflict; the op is parked until the user decides. */
  conflict?: FieldConflict[];
  /** Server record at the time of the conflict (basis for the resolution op). */
  server?: Record<string, unknown>;
  /** Set when the server rejected the op for good. */
  rejected?: ApiErrorBody;
}

export interface ExportDocument {
  format: 'giftkeeper-export';
  version: number;
  exported_at: string;
  [k: string]: unknown;
}
