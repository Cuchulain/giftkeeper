// Writable fields and defaults per syncable entity (what the API accepts on create/update).
// Unknown fields are rejected by the server (422 forbidden_field), so only these are ever sent.

import type { EntityMap, EntityName } from './types';

export const WRITABLE: { [E in EntityName]: readonly (keyof EntityMap[E] & string)[] } = {
  group: ['name', 'sort_order'],
  person: [
    'name',
    'nickname',
    'photo_id',
    'avatar_color',
    'birth_date',
    'name_day',
    'group_id',
    'notes',
    'interests',
    'favorite_colors',
    'clothing_size',
    'shoe_size',
    'default_budget',
    'archived'
  ],
  season: ['name', 'year', 'budget', 'notes', 'archived'],
  event: [
    'name',
    'kind',
    'date',
    'year',
    'icon',
    'color',
    'budget',
    'notes',
    'recurring',
    'status',
    'season_id',
    'person_id'
  ],
  event_recipient: ['event_id', 'person_id', 'budget'],
  gift: [
    'title',
    'description',
    'event_id',
    'category',
    'priority',
    'estimated_price',
    'actual_price',
    'shipping_cost',
    'refunded_amount',
    'payment_status',
    'store',
    'url',
    'photo_id',
    'ordered_at',
    'expected_delivery_at',
    'delivered_at',
    'order_number',
    'tracking_url',
    'hiding_place',
    'private_note',
    'purchased_by',
    'wrapped_by',
    'status',
    'split_mode',
    'visibility',
    'recipients',
    'shared_with'
  ]
};

/** Defaults used for locally created records (mirrors the server's column defaults). */
export const DEFAULTS: { [E in EntityName]: Omit<EntityMap[E], 'id' | 'version' | 'created_at' | 'updated_at'> } = {
  group: { name: '', builtin: null, sort_order: 0 },
  person: {
    name: '',
    nickname: null,
    photo_id: null,
    avatar_color: null,
    birth_date: null,
    name_day: null,
    group_id: null,
    notes: null,
    interests: null,
    favorite_colors: null,
    clothing_size: null,
    shoe_size: null,
    default_budget: null,
    archived: false,
    created_by: null
  },
  season: { name: '', year: 0, budget: null, notes: null, archived: false, created_by: null },
  event: {
    name: '',
    kind: 'custom',
    date: '',
    year: 0,
    icon: 'gift',
    color: '#2f5d50',
    budget: null,
    notes: null,
    recurring: false,
    status: 'active',
    season_id: null,
    person_id: null,
    source_event_id: null,
    created_by: null
  },
  event_recipient: { event_id: '', person_id: '', budget: null },
  gift: {
    owner_id: '',
    title: '',
    description: null,
    event_id: null,
    category: null,
    priority: 'normal',
    estimated_price: null,
    actual_price: null,
    shipping_cost: null,
    refunded_amount: null,
    payment_status: 'unpaid',
    store: null,
    url: null,
    photo_id: null,
    ordered_at: null,
    expected_delivery_at: null,
    delivered_at: null,
    order_number: null,
    tracking_url: null,
    hiding_place: null,
    private_note: null,
    purchased_by: null,
    wrapped_by: null,
    status: 'idea',
    split_mode: 'equal',
    visibility: 'shared',
    recipients: [],
    shared_with: []
  }
};

/** Deep value equality for JSON-like values (arrays of objects for recipients). */
export function jsonEqual(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== typeof b || a === null || b === null || typeof a !== 'object') return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  if (Array.isArray(a) && Array.isArray(b)) {
    return a.length === b.length && a.every((x, i) => jsonEqual(x, b[i]));
  }
  const ka = Object.keys(a as object);
  const kb = Object.keys(b as object);
  return ka.length === kb.length && ka.every((k) => jsonEqual((a as Record<string, unknown>)[k], (b as Record<string, unknown>)[k]));
}

/** Writable-field subset of a record. */
export function pickWritable<E extends EntityName>(entity: E, rec: Record<string, unknown>): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const f of WRITABLE[entity]) if (f in rec) out[f] = rec[f];
  return out;
}
