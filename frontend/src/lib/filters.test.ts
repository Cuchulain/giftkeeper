import { describe, expect, it } from 'vitest';
import { applyFilters, DEFAULT_FILTERS, filtersToParams, parseFilters, type FilterContext, type GiftFilters } from './filters';
import type { Gift, GiftEvent, Person } from './types';

const person = (id: string, name: string, group_id: string | null, nickname: string | null = null) =>
  ({ id, name, group_id, nickname }) as Person;
const event = (id: string, year: number, date: string, season_id: string | null = null) =>
  ({ id, year, date, season_id }) as GiftEvent;

function gift(id: string, over: Partial<Gift> = {}): Gift {
  return {
    id,
    owner_id: 'u',
    title: id,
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
    shared_with: [],
    version: 1,
    created_at: '2026-01-01T00:00:00.000Z',
    updated_at: '2026-01-01T00:00:00.000Z',
    ...over
  };
}

const ctx: FilterContext = {
  events: new Map([
    ['e26', event('e26', 2026, '2026-12-24', 's26')],
    ['e25', event('e25', 2025, '2025-12-24', 's25')]
  ]),
  people: new Map([
    ['anna', person('anna', 'Anna Nováková', 'fam', 'Ančí')],
    ['bob', person('bob', 'Bob', 'friends')]
  ])
};

const gifts = [
  gift('book', { title: 'Kniha o lese', event_id: 'e26', recipients: [{ person_id: 'anna', share_amount: null }], estimated_price: 40000, status: 'selected', priority: 'high', store: 'Knihkupectví', category: 'knihy' }),
  gift('lego', { title: 'Lego', event_id: 'e25', recipients: [{ person_id: 'bob', share_amount: null }], actual_price: 150000, shipping_cost: 9900, status: 'shipping', payment_status: 'paid' }),
  gift('idea', { title: 'Nápad bez události', status: 'idea', private_note: 'tajná poznámka' }),
  gift('cancelled', { title: 'Zrušený', event_id: 'e26', recipients: [{ person_id: 'bob', share_amount: null }], status: 'cancelled' }),
  gift('wrapped', { title: 'Zabalený', event_id: 'e26', recipients: [{ person_id: 'anna', share_amount: null }, { person_id: 'bob', share_amount: null }], status: 'wrapped', priority: 'low' })
];

const f = (over: Partial<GiftFilters>): GiftFilters => ({ ...DEFAULT_FILTERS, ...over });
const ids = (over: Partial<GiftFilters>) => applyFilters(gifts, f(over), ctx).map((g) => g.id).sort();

describe('applyFilters', () => {
  it('searches title, description, store, category, private note and recipients (case-insensitive)', () => {
    expect(ids({ q: 'LES' })).toEqual(['book']);
    expect(ids({ q: 'knihkup' })).toEqual(['book']);
    expect(ids({ q: 'KNIHY' })).toEqual(['book']);
    expect(ids({ q: 'tajná' })).toEqual(['idea']);
    expect(ids({ q: 'nováková' })).toEqual(['book', 'wrapped']);
    expect(ids({ q: 'ančí' })).toEqual(['book', 'wrapped']);
  });
  it('filters by year, season, event and no-event', () => {
    expect(ids({ year: 2025 })).toEqual(['lego']);
    expect(ids({ season_id: 's26' })).toEqual(['book', 'cancelled', 'wrapped']);
    expect(ids({ event_id: 'e25' })).toEqual(['lego']);
    expect(ids({ event_id: 'none' })).toEqual(['idea']);
  });
  it('filters by person and group via recipients', () => {
    expect(ids({ person_id: 'bob' })).toEqual(['cancelled', 'lego', 'wrapped']);
    expect(ids({ group_id: 'fam' })).toEqual(['book', 'wrapped']);
  });
  it('filters by status and priority lists', () => {
    expect(ids({ status: ['idea', 'wrapped'] })).toEqual(['idea', 'wrapped']);
    expect(ids({ priority: ['high', 'low'] })).toEqual(['book', 'wrapped']);
  });
  it('filters by price range on the effective total (price + shipping)', () => {
    expect(ids({ min_price: 100000 })).toEqual(['lego']);
    expect(ids({ max_price: 40000, min_price: 1 })).toEqual(['book']);
  });
  it('implements the quick filters like the server', () => {
    expect(ids({ unpaid: true })).toEqual(['book', 'idea', 'wrapped']); // cancelled excluded, lego paid
    expect(ids({ unwrapped: true })).toEqual(['book', 'lego']);
    expect(ids({ undelivered: true })).toEqual(['lego']);
    expect(ids({ ideas: true })).toEqual(['idea']);
  });
  it('combines filters with AND', () => {
    expect(ids({ year: 2026, person_id: 'anna', status: ['wrapped'] })).toEqual(['wrapped']);
  });
  it('sorts by price and title in both directions with a stable tie-break', () => {
    expect(applyFilters(gifts, f({ sort: 'price', order: 'desc' }), ctx).map((g) => g.id).slice(0, 2)).toEqual(['lego', 'book']);
    expect(applyFilters(gifts, f({ sort: 'title', order: 'asc' }), ctx).map((g) => g.title)[0]).toBe('Kniha o lese');
    expect(applyFilters(gifts, f({ sort: 'event_date', order: 'asc' }), ctx).map((g) => g.id)[1]).toBe('lego');
    expect(applyFilters(gifts, f({ sort: 'priority', order: 'desc' }), ctx)[0]?.id).toBe('book');
  });
});

describe('query params', () => {
  it('round-trips and ignores invalid values', () => {
    const filters = f({ q: 'x', year: 2026, status: ['idea', 'given'], priority: ['high'], min_price: 100, unpaid: true, sort: 'price', order: 'asc', event_id: 'none' });
    const params = new URLSearchParams(filtersToParams(filters));
    expect(parseFilters(params)).toEqual(filters);
    const bad = parseFilters(new URLSearchParams('status=idea,bogus&year=abc&sort=evil&order=x&min_price=-1'));
    expect(bad.status).toEqual(['idea']);
    expect(bad.year).toBeNull();
    expect(bad.sort).toBe('updated_at');
    expect(bad.order).toBe('desc');
    expect(bad.min_price).toBeNull();
  });
  it('omits defaults', () => {
    expect(filtersToParams(DEFAULT_FILTERS)).toEqual({});
  });
});
