// Exact mirror of the "Finance (normative)" section of docs/api.md (and backend/src/money.rs).
// All amounts are integer haléře. Allocation uses BigInt so that large amounts never lose precision.

import type { Gift, GiftStatus, Money } from './types';

type GiftFinanceInput = Pick<
  Gift,
  | 'status'
  | 'payment_status'
  | 'estimated_price'
  | 'actual_price'
  | 'shipping_cost'
  | 'refunded_amount'
  | 'split_mode'
  | 'recipients'
>;

export const PLANNED_STATUSES: readonly GiftStatus[] = ['idea', 'selected'];
export const COMMITTED_STATUSES: readonly GiftStatus[] = ['ordered', 'shipping', 'delivered', 'wrapped', 'given'];
export const GONE_STATUSES: readonly GiftStatus[] = ['cancelled', 'returned'];
export const READY_STATUSES: readonly GiftStatus[] = ['wrapped', 'given'];

export function zeroMoney(): Money {
  return { planned: 0, committed: 0, paid: 0, refunded: 0, net_paid: 0, expected: 0 };
}

export function addMoney(a: Money, b: Money): Money {
  return {
    planned: a.planned + b.planned,
    committed: a.committed + b.committed,
    paid: a.paid + b.paid,
    refunded: a.refunded + b.refunded,
    net_paid: a.net_paid + b.net_paid,
    expected: a.expected + b.expected
  };
}

export function isGone(status: GiftStatus): boolean {
  return status === 'cancelled' || status === 'returned';
}

/** `actual_price ?? estimated_price ?? 0` */
export function giftPrice(g: Pick<Gift, 'actual_price' | 'estimated_price'>): number {
  return g.actual_price ?? g.estimated_price ?? 0;
}

/** `price + shipping_cost` */
export function giftTotal(g: Pick<Gift, 'actual_price' | 'estimated_price' | 'shipping_cost'>): number {
  return giftPrice(g) + (g.shipping_cost ?? 0);
}

/** Money of one gift (whole gift, not allocated to recipients). */
export function giftMoney(g: GiftFinanceInput): Money {
  const total = giftTotal(g);
  const planned = PLANNED_STATUSES.includes(g.status) ? total : 0;
  const committed = COMMITTED_STATUSES.includes(g.status) ? total : 0;
  const paid = g.payment_status === 'paid' || g.payment_status === 'refunded' ? total : 0;
  const refunded = g.refunded_amount ?? 0;
  const net_paid = paid - refunded;
  const expected = isGone(g.status) ? net_paid : planned + committed;
  return { planned, committed, paid, refunded, net_paid, expected };
}

/**
 * Largest-remainder allocation of `amount` by `weights`.
 * - integer arithmetic only (BigInt), parts always sum to `amount`
 * - ties are broken by position (recipient order)
 * - all-zero weights fall back to equal weights
 * - an empty weight list returns an empty list
 */
export function allocate(amount: number, weights: readonly number[]): number[] {
  const n = weights.length;
  if (n === 0) return [];
  if (amount === 0) return weights.map(() => 0);
  const negative = amount < 0;
  const abs = BigInt(negative ? -amount : amount);
  let w = weights.map((x) => BigInt(Math.max(0, Math.trunc(x))));
  let total = w.reduce((a, b) => a + b, 0n);
  if (total === 0n) {
    w = w.map(() => 1n);
    total = BigInt(n);
  }
  const base: bigint[] = [];
  const rem: bigint[] = [];
  let given = 0n;
  for (const wi of w) {
    const prod = abs * wi;
    const q = prod / total;
    base.push(q);
    rem.push(prod % total);
    given += q;
  }
  let left = Number(abs - given);
  const order = rem.map((r, i) => ({ r, i })).sort((a, b) => (a.r === b.r ? a.i - b.i : a.r > b.r ? -1 : 1));
  for (const { i } of order) {
    if (left <= 0) break;
    base[i] = (base[i] as bigint) + 1n;
    left--;
  }
  return base.map((b) => (negative ? -Number(b) : Number(b)));
}

/** Weights per recipient (in recipient order): equal → 1, manual → share_amount. */
export function giftWeights(g: Pick<Gift, 'split_mode' | 'recipients'>): number[] {
  if (g.split_mode === 'manual') return g.recipients.map((r) => r.share_amount ?? 0);
  return g.recipients.map(() => 1);
}

/** Money of one gift allocated to each of its recipients (same recipient order). */
export function allocateGiftMoney(g: GiftFinanceInput): { person_id: string; money: Money }[] {
  const m = giftMoney(g);
  const w = giftWeights(g);
  const parts = {
    planned: allocate(m.planned, w),
    committed: allocate(m.committed, w),
    paid: allocate(m.paid, w),
    refunded: allocate(m.refunded, w),
    net_paid: allocate(m.net_paid, w),
    expected: allocate(m.expected, w)
  };
  return g.recipients.map((r, i) => ({
    person_id: r.person_id,
    money: {
      planned: parts.planned[i] ?? 0,
      committed: parts.committed[i] ?? 0,
      paid: parts.paid[i] ?? 0,
      refunded: parts.refunded[i] ?? 0,
      net_paid: parts.net_paid[i] ?? 0,
      expected: parts.expected[i] ?? 0
    }
  }));
}

/** Sum of gifts, each counted once (events, seasons, year). */
export function sumGiftMoney(gifts: Iterable<GiftFinanceInput>): Money {
  let acc = zeroMoney();
  for (const g of gifts) acc = addMoney(acc, giftMoney(g));
  return acc;
}

/** Sum of allocated shares for one person across gifts. */
export function personMoney(personId: string, gifts: Iterable<GiftFinanceInput>): Money {
  let acc = zeroMoney();
  for (const g of gifts) {
    for (const part of allocateGiftMoney(g)) {
      if (part.person_id === personId) acc = addMoney(acc, part.money);
    }
  }
  return acc;
}

export interface BudgetLineLocal extends Money {
  budget: number | null;
  remaining: number | null;
  over_budget: boolean;
}

/** `remaining = budget − expected`, `over_budget = expected > budget`. */
export function budgetLine(money: Money, budget: number | null): BudgetLineLocal {
  return {
    ...money,
    budget,
    remaining: budget === null ? null : budget - money.expected,
    over_budget: budget !== null && money.expected > budget
  };
}

/** Per-person live preview of a gift form: price+shipping split by weights. */
export function splitPreview(
  total: number,
  mode: 'equal' | 'manual',
  recipients: readonly { person_id: string; share_amount: number | null }[]
): { person_id: string; amount: number }[] {
  const weights = mode === 'manual' ? recipients.map((r) => r.share_amount ?? 0) : recipients.map(() => 1);
  const parts = allocate(total, weights);
  return recipients.map((r, i) => ({ person_id: r.person_id, amount: parts[i] ?? 0 }));
}
