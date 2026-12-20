// Client-side search / filter / sort over local gifts. Mirrors the query parameters of `GET /api/gifts`
// (docs/api.md): q, year, season_id, event_id (`none`), person_id, group_id, status, priority,
// min_price, max_price, unpaid, unwrapped, undelivered, ideas, sort, order.

import { giftTotal, isGone } from './finance';
import type { Gift, GiftEvent, GiftStatus, Group, Person, Priority } from './types';

export const SORT_KEYS = [
  'title',
  'price',
  'status',
  'priority',
  'created_at',
  'updated_at',
  'event_date',
  'expected_delivery_at'
] as const;
export type SortKey = (typeof SORT_KEYS)[number];

export interface GiftFilters {
  q: string;
  year: number | null;
  season_id: string | null;
  event_id: string | null; // `none` = gifts without an event
  person_id: string | null;
  group_id: string | null;
  status: GiftStatus[];
  priority: Priority[];
  min_price: number | null; // haléře
  max_price: number | null; // haléře
  unpaid: boolean;
  unwrapped: boolean;
  undelivered: boolean;
  ideas: boolean;
  sort: SortKey;
  order: 'asc' | 'desc';
}

export const DEFAULT_FILTERS: GiftFilters = {
  q: '',
  year: null,
  season_id: null,
  event_id: null,
  person_id: null,
  group_id: null,
  status: [],
  priority: [],
  min_price: null,
  max_price: null,
  unpaid: false,
  unwrapped: false,
  undelivered: false,
  ideas: false,
  sort: 'updated_at',
  order: 'desc'
};

export interface FilterContext {
  events: ReadonlyMap<string, GiftEvent>;
  people: ReadonlyMap<string, Person>;
  groups?: ReadonlyMap<string, Group>;
}

const STATUS_VALUES: readonly string[] = ['idea', 'selected', 'ordered', 'shipping', 'delivered', 'wrapped', 'given', 'cancelled', 'returned'];
const PRIORITY_VALUES: readonly string[] = ['low', 'normal', 'high'];
const UNWRAPPED: readonly GiftStatus[] = ['selected', 'ordered', 'shipping', 'delivered'];
const UNDELIVERED: readonly GiftStatus[] = ['ordered', 'shipping'];

function intOrNull(v: string | null): number | null {
  if (v === null || !/^\d+$/.test(v)) return null;
  const n = Number(v);
  return Number.isSafeInteger(n) ? n : null;
}

function list<T extends string>(v: string | null, allowed: readonly string[]): T[] {
  if (!v) return [];
  return v.split(',').filter((x) => allowed.includes(x)) as T[];
}

export function parseFilters(params: URLSearchParams): GiftFilters {
  const sort = params.get('sort');
  const order = params.get('order');
  return {
    q: params.get('q') ?? '',
    year: intOrNull(params.get('year')),
    season_id: params.get('season_id') || null,
    event_id: params.get('event_id') || null,
    person_id: params.get('person_id') || null,
    group_id: params.get('group_id') || null,
    status: list<GiftStatus>(params.get('status'), STATUS_VALUES),
    priority: list<Priority>(params.get('priority'), PRIORITY_VALUES),
    min_price: intOrNull(params.get('min_price')),
    max_price: intOrNull(params.get('max_price')),
    unpaid: params.get('unpaid') === 'true',
    unwrapped: params.get('unwrapped') === 'true',
    undelivered: params.get('undelivered') === 'true',
    ideas: params.get('ideas') === 'true',
    sort: (SORT_KEYS as readonly string[]).includes(sort ?? '') ? (sort as SortKey) : DEFAULT_FILTERS.sort,
    order: order === 'asc' ? 'asc' : 'desc'
  };
}

/** Query-string params (only non-default values) for a filter set. */
export function filtersToParams(f: GiftFilters): Record<string, string> {
  const out: Record<string, string> = {};
  if (f.q) out.q = f.q;
  if (f.year !== null) out.year = String(f.year);
  if (f.season_id) out.season_id = f.season_id;
  if (f.event_id) out.event_id = f.event_id;
  if (f.person_id) out.person_id = f.person_id;
  if (f.group_id) out.group_id = f.group_id;
  if (f.status.length) out.status = f.status.join(',');
  if (f.priority.length) out.priority = f.priority.join(',');
  if (f.min_price !== null) out.min_price = String(f.min_price);
  if (f.max_price !== null) out.max_price = String(f.max_price);
  if (f.unpaid) out.unpaid = 'true';
  if (f.unwrapped) out.unwrapped = 'true';
  if (f.undelivered) out.undelivered = 'true';
  if (f.ideas) out.ideas = 'true';
  if (f.sort !== DEFAULT_FILTERS.sort) out.sort = f.sort;
  if (f.order !== DEFAULT_FILTERS.order) out.order = f.order;
  return out;
}

export function activeFilterCount(f: GiftFilters): number {
  const p = filtersToParams(f);
  delete p.q;
  delete p.sort;
  delete p.order;
  return Object.keys(p).length;
}

const PRIORITY_RANK: Record<Priority, number> = { low: 0, normal: 1, high: 2 };
const STATUS_RANK: Record<GiftStatus, number> = {
  idea: 0,
  selected: 1,
  ordered: 2,
  shipping: 3,
  delivered: 4,
  wrapped: 5,
  given: 6,
  cancelled: 7,
  returned: 8
};

function matchesQuery(g: Gift, q: string, ctx: FilterContext): boolean {
  const needle = q.toLowerCase();
  const hay: (string | null)[] = [g.title, g.description, g.store, g.category, g.private_note];
  for (const r of g.recipients) {
    const p = ctx.people.get(r.person_id);
    if (p) hay.push(p.name, p.nickname);
  }
  return hay.some((h) => h !== null && h.toLowerCase().includes(needle));
}

export function matchesFilters(g: Gift, f: GiftFilters, ctx: FilterContext): boolean {
  const ev = g.event_id ? ctx.events.get(g.event_id) : undefined;
  if (f.q.trim() !== '' && !matchesQuery(g, f.q.trim(), ctx)) return false;
  if (f.year !== null && ev?.year !== f.year) return false;
  if (f.season_id !== null && ev?.season_id !== f.season_id) return false;
  if (f.event_id !== null) {
    if (f.event_id === 'none') {
      if (g.event_id !== null) return false;
    } else if (g.event_id !== f.event_id) return false;
  }
  if (f.person_id !== null && !g.recipients.some((r) => r.person_id === f.person_id)) return false;
  if (f.group_id !== null) {
    const inGroup = g.recipients.some((r) => ctx.people.get(r.person_id)?.group_id === f.group_id);
    if (!inGroup) return false;
  }
  if (f.status.length > 0 && !f.status.includes(g.status)) return false;
  if (f.priority.length > 0 && !f.priority.includes(g.priority)) return false;
  if (f.min_price !== null || f.max_price !== null) {
    const total = giftTotal(g);
    if (f.min_price !== null && total < f.min_price) return false;
    if (f.max_price !== null && total > f.max_price) return false;
  }
  if (f.unpaid && !(g.payment_status === 'unpaid' && !isGone(g.status))) return false;
  if (f.unwrapped && !UNWRAPPED.includes(g.status)) return false;
  if (f.undelivered && !UNDELIVERED.includes(g.status)) return false;
  if (f.ideas && g.status !== 'idea') return false;
  return true;
}

function compare(a: Gift, b: Gift, key: SortKey, ctx: FilterContext): number {
  switch (key) {
    case 'title':
      return a.title.localeCompare(b.title, 'cs');
    case 'price':
      return giftTotal(a) - giftTotal(b);
    case 'status':
      return STATUS_RANK[a.status] - STATUS_RANK[b.status];
    case 'priority':
      return PRIORITY_RANK[a.priority] - PRIORITY_RANK[b.priority];
    case 'created_at':
      return a.created_at < b.created_at ? -1 : a.created_at > b.created_at ? 1 : 0;
    case 'updated_at':
      return a.updated_at < b.updated_at ? -1 : a.updated_at > b.updated_at ? 1 : 0;
    case 'event_date': {
      const da = a.event_id ? (ctx.events.get(a.event_id)?.date ?? '') : '';
      const db = b.event_id ? (ctx.events.get(b.event_id)?.date ?? '') : '';
      return da < db ? -1 : da > db ? 1 : 0;
    }
    case 'expected_delivery_at': {
      const da = a.expected_delivery_at ?? '';
      const db = b.expected_delivery_at ?? '';
      return da < db ? -1 : da > db ? 1 : 0;
    }
  }
}

/** Filter and sort; the sort is stable with `id` as the final tie-breaker. */
export function applyFilters(gifts: Iterable<Gift>, f: GiftFilters, ctx: FilterContext): Gift[] {
  const out: Gift[] = [];
  for (const g of gifts) if (matchesFilters(g, f, ctx)) out.push(g);
  const dir = f.order === 'asc' ? 1 : -1;
  out.sort((a, b) => dir * compare(a, b, f.sort, ctx) || (a.id < b.id ? -1 : 1));
  return out;
}
