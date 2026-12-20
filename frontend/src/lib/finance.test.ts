import { describe, expect, it } from 'vitest';
import {
  addMoney,
  allocate,
  allocateGiftMoney,
  budgetLine,
  giftMoney,
  giftTotal,
  personMoney,
  splitPreview,
  sumGiftMoney,
  zeroMoney
} from './finance';
import type { Gift } from './types';

type G = Pick<
  Gift,
  'status' | 'payment_status' | 'estimated_price' | 'actual_price' | 'shipping_cost' | 'refunded_amount' | 'split_mode' | 'recipients'
>;

function gift(over: Partial<G> = {}): G {
  return {
    status: 'idea',
    payment_status: 'unpaid',
    estimated_price: null,
    actual_price: null,
    shipping_cost: null,
    refunded_amount: null,
    split_mode: 'equal',
    recipients: [{ person_id: 'a', share_amount: null }],
    ...over
  };
}

describe('giftMoney', () => {
  it('uses actual price over estimate and adds shipping', () => {
    const g = gift({ estimated_price: 100000, actual_price: 90000, shipping_cost: 9900 });
    expect(giftTotal(g)).toBe(99900);
    const m = giftMoney(g);
    expect(m.planned).toBe(99900);
    expect(m.committed).toBe(0);
    expect(m.expected).toBe(99900);
  });

  it('treats nulls as zero', () => {
    expect(giftMoney(gift())).toEqual(zeroMoney());
  });

  it('planned for idea/selected, committed for ordered..given', () => {
    for (const status of ['idea', 'selected'] as const) {
      const m = giftMoney(gift({ status, estimated_price: 1000 }));
      expect([m.planned, m.committed, m.expected]).toEqual([1000, 0, 1000]);
    }
    for (const status of ['ordered', 'shipping', 'delivered', 'wrapped', 'given'] as const) {
      const m = giftMoney(gift({ status, estimated_price: 1000 }));
      expect([m.planned, m.committed, m.expected]).toEqual([0, 1000, 1000]);
    }
  });

  it('paid counts for paid and refunded payment status; net_paid subtracts refunds', () => {
    const paid = giftMoney(gift({ status: 'given', payment_status: 'paid', actual_price: 5000 }));
    expect(paid.paid).toBe(5000);
    expect(paid.net_paid).toBe(5000);
    const part = giftMoney(gift({ status: 'given', payment_status: 'refunded', actual_price: 5000, refunded_amount: 2000 }));
    expect(part.paid).toBe(5000);
    expect(part.refunded).toBe(2000);
    expect(part.net_paid).toBe(3000);
    expect(part.expected).toBe(5000);
  });

  it('cancelled and returned gifts only count money really gone (net_paid)', () => {
    const unpaid = giftMoney(gift({ status: 'cancelled', actual_price: 5000 }));
    expect(unpaid.expected).toBe(0);
    expect(unpaid.planned + unpaid.committed).toBe(0);
    const refunded = giftMoney(gift({ status: 'returned', payment_status: 'refunded', actual_price: 5000, refunded_amount: 5000 }));
    expect(refunded.expected).toBe(0);
    const partial = giftMoney(gift({ status: 'returned', payment_status: 'refunded', actual_price: 5000, refunded_amount: 3500 }));
    expect(partial.expected).toBe(1500);
    const paidCancelled = giftMoney(gift({ status: 'cancelled', payment_status: 'paid', actual_price: 5000, shipping_cost: 100 }));
    expect(paidCancelled.expected).toBe(5100);
  });
});

describe('allocate (largest remainder)', () => {
  it('splits equally with ties by recipient order', () => {
    expect(allocate(100, [1, 1, 1])).toEqual([34, 33, 33]);
    expect(allocate(1, [1, 1])).toEqual([1, 0]);
    expect(allocate(10, [3, 1])).toEqual([8, 2]);
  });
  it('splits by manual weights and the parts sum to the amount', () => {
    const parts = allocate(10000, [3333, 3333, 3334]);
    expect(parts.reduce((a, b) => a + b, 0)).toBe(10000);
    expect(allocate(1000, [700, 300])).toEqual([700, 300]);
    expect(allocate(999, [1, 2])).toEqual([333, 666]);
  });
  it('falls back to equal weights when all weights are zero', () => {
    expect(allocate(100, [0, 0, 0])).toEqual([34, 33, 33]);
  });
  it('handles zero amount, empty weights and huge amounts without precision loss', () => {
    expect(allocate(0, [1, 2])).toEqual([0, 0]);
    expect(allocate(5, [])).toEqual([]);
    const big = 100_000_000_000;
    const parts = allocate(big, [99_999_999_999, 1, 7]);
    expect(parts.reduce((a, b) => a + b, 0)).toBe(big);
  });
  it('keeps the sum for negative amounts (net_paid below zero)', () => {
    const parts = allocate(-101, [1, 1]);
    expect(parts.reduce((a, b) => a + b, 0)).toBe(-101);
  });
  it('is stable over many shapes: sum invariant', () => {
    for (let amount = 0; amount < 300; amount += 7) {
      for (const w of [[1], [1, 1], [1, 2, 3], [0, 5], [7, 7, 7, 7], [1, 0, 0, 1]]) {
        expect(allocate(amount, w).reduce((a, b) => a + b, 0)).toBe(amount);
      }
    }
  });
});

describe('shared gifts', () => {
  const shared = gift({
    status: 'ordered',
    actual_price: 30000,
    shipping_cost: 100,
    recipients: [
      { person_id: 'a', share_amount: null },
      { person_id: 'b', share_amount: null },
      { person_id: 'c', share_amount: null }
    ]
  });

  it('counts once in event totals', () => {
    expect(sumGiftMoney([shared]).expected).toBe(30100);
  });

  it('allocates equally with largest remainder; parts sum to the total', () => {
    const parts = allocateGiftMoney(shared);
    expect(parts.map((p) => p.money.expected)).toEqual([10034, 10033, 10033]);
    expect(parts.reduce((s, p) => s + p.money.committed, 0)).toBe(30100);
    expect(personMoney('a', [shared]).committed).toBe(10034);
  });

  it('allocates manual shares by weight', () => {
    const manual = gift({
      status: 'selected',
      estimated_price: 10000,
      split_mode: 'manual',
      recipients: [
        { person_id: 'a', share_amount: 7000 },
        { person_id: 'b', share_amount: 3000 }
      ]
    });
    expect(allocateGiftMoney(manual).map((p) => p.money.planned)).toEqual([7000, 3000]);
    expect(splitPreview(10000, 'manual', manual.recipients)).toEqual([
      { person_id: 'a', amount: 7000 },
      { person_id: 'b', amount: 3000 }
    ]);
  });

  it('manual split with all-zero shares behaves like equal', () => {
    const z = gift({
      estimated_price: 101,
      split_mode: 'manual',
      recipients: [
        { person_id: 'a', share_amount: 0 },
        { person_id: 'b', share_amount: 0 }
      ]
    });
    expect(allocateGiftMoney(z).map((p) => p.money.planned)).toEqual([51, 50]);
  });

  it('allocates refunds and net_paid of a returned shared gift independently, each summing exactly', () => {
    const g = gift({
      status: 'returned',
      payment_status: 'refunded',
      actual_price: 10000,
      refunded_amount: 9999,
      recipients: [
        { person_id: 'a', share_amount: null },
        { person_id: 'b', share_amount: null },
        { person_id: 'c', share_amount: null }
      ]
    });
    const parts = allocateGiftMoney(g);
    expect(parts.reduce((s, p) => s + p.money.refunded, 0)).toBe(9999);
    expect(parts.reduce((s, p) => s + p.money.expected, 0)).toBe(1);
  });

  it('a gift without recipients allocates nothing but still counts in totals', () => {
    const g = gift({ recipients: [], estimated_price: 500 });
    expect(allocateGiftMoney(g)).toEqual([]);
    expect(sumGiftMoney([g]).planned).toBe(500);
  });
});

describe('budgetLine', () => {
  it('computes remaining and over_budget', () => {
    const money = addMoney(zeroMoney(), { ...zeroMoney(), expected: 12000 });
    expect(budgetLine(money, 10000)).toMatchObject({ remaining: -2000, over_budget: true });
    expect(budgetLine(money, 12000)).toMatchObject({ remaining: 0, over_budget: false });
    expect(budgetLine(money, null)).toMatchObject({ remaining: null, over_budget: false });
  });
});
