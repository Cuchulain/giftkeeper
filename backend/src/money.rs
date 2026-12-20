//! Finance rules (docs/api.md "Finance"). All amounts are `i64` minor units (haléře).

use std::ops::AddAssign;

use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Money {
    pub planned: i64,
    pub committed: i64,
    pub paid: i64,
    pub refunded: i64,
    pub net_paid: i64,
    pub expected: i64,
}

impl AddAssign for Money {
    fn add_assign(&mut self, o: Money) {
        self.planned += o.planned;
        self.committed += o.committed;
        self.paid += o.paid;
        self.refunded += o.refunded;
        self.net_paid += o.net_paid;
        self.expected += o.expected;
    }
}

impl Money {
    /// Re-derives `net_paid` and `expected` from the four base components.
    fn derive(planned: i64, committed: i64, paid: i64, refunded: i64, active: bool) -> Money {
        let net_paid = paid - refunded;
        Money {
            planned,
            committed,
            paid,
            refunded,
            net_paid,
            expected: if active {
                planned + committed
            } else {
                net_paid
            },
        }
    }
}

/// `Money` plus budget comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct BudgetLine {
    #[serde(flatten)]
    pub money: Money,
    pub budget: Option<i64>,
    pub remaining: Option<i64>,
    pub over_budget: bool,
}

pub fn budget_line(money: Money, budget: Option<i64>) -> BudgetLine {
    BudgetLine {
        money,
        budget,
        remaining: budget.map(|b| b - money.expected),
        over_budget: budget.is_some_and(|b| money.expected > b),
    }
}

/// Money-relevant data of one gift.
#[derive(Clone, Debug)]
pub struct GiftFinance<'a> {
    pub status: &'a str,
    pub payment_status: &'a str,
    pub estimated_price: Option<i64>,
    pub actual_price: Option<i64>,
    pub shipping_cost: Option<i64>,
    pub refunded_amount: Option<i64>,
}

/// Statuses that still count as a gift to be given.
pub fn is_active_status(status: &str) -> bool {
    !matches!(status, "cancelled" | "returned")
}

/// Status ∈ {wrapped, given}: nothing left to do for the gift.
pub fn is_ready_status(status: &str) -> bool {
    matches!(status, "wrapped" | "given")
}

pub fn gift_total(g: &GiftFinance) -> i64 {
    g.actual_price.or(g.estimated_price).unwrap_or(0) + g.shipping_cost.unwrap_or(0)
}

pub fn gift_money(g: &GiftFinance) -> Money {
    let total = gift_total(g);
    let planned = if matches!(g.status, "idea" | "selected") {
        total
    } else {
        0
    };
    let committed = if matches!(
        g.status,
        "ordered" | "shipping" | "delivered" | "wrapped" | "given"
    ) {
        total
    } else {
        0
    };
    let paid = if matches!(g.payment_status, "paid" | "refunded") {
        total
    } else {
        0
    };
    let refunded = g.refunded_amount.unwrap_or(0);
    Money::derive(
        planned,
        committed,
        paid,
        refunded,
        is_active_status(g.status),
    )
}

/// Largest-remainder allocation of `amount` over `weights`.
///
/// The parts always sum to `amount`. Ties are resolved in favour of the lower index. All-zero
/// weights fall back to equal weights. Negative amounts are allocated symmetrically.
pub fn allocate(amount: i64, weights: &[i64]) -> Vec<i64> {
    let n = weights.len();
    if n == 0 {
        return Vec::new();
    }
    let equal;
    let weights: &[i64] = if weights.iter().all(|&w| w <= 0) {
        equal = vec![1i64; n];
        &equal
    } else {
        weights
    };
    let sign: i128 = if amount < 0 { -1 } else { 1 };
    let abs = (amount as i128).abs();
    let w: Vec<i128> = weights.iter().map(|&w| w.max(0) as i128).collect();
    let total_w: i128 = w.iter().sum();
    let mut parts: Vec<i128> = Vec::with_capacity(n);
    let mut rems: Vec<(i128, usize)> = Vec::with_capacity(n);
    for (i, wi) in w.iter().enumerate() {
        let prod = abs * wi;
        parts.push(prod / total_w);
        rems.push((prod % total_w, i));
    }
    let mut left = abs - parts.iter().sum::<i128>();
    rems.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, i) in rems {
        if left == 0 {
            break;
        }
        parts[i] += 1;
        left -= 1;
    }
    parts.into_iter().map(|p| (p * sign) as i64).collect()
}

/// Weights of a gift's recipients (in recipient order).
pub fn gift_weights(split_mode: &str, shares: &[Option<i64>]) -> Vec<i64> {
    if split_mode == "manual" {
        shares.iter().map(|s| s.unwrap_or(0)).collect()
    } else {
        vec![1; shares.len()]
    }
}

/// Splits a gift's money per recipient. Each base component is allocated separately and the
/// derived fields are recomputed, so `Σ parts == whole` holds for every field.
pub fn allocate_money(m: &Money, active: bool, weights: &[i64]) -> Vec<Money> {
    let planned = allocate(m.planned, weights);
    let committed = allocate(m.committed, weights);
    let paid = allocate(m.paid, weights);
    let refunded = allocate(m.refunded, weights);
    (0..weights.len())
        .map(|i| Money::derive(planned[i], committed[i], paid[i], refunded[i], active))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gf<'a>(
        status: &'a str,
        pay: &'a str,
        est: Option<i64>,
        act: Option<i64>,
        ship: Option<i64>,
        refund: Option<i64>,
    ) -> GiftFinance<'a> {
        GiftFinance {
            status,
            payment_status: pay,
            estimated_price: est,
            actual_price: act,
            shipping_cost: ship,
            refunded_amount: refund,
        }
    }

    #[test]
    fn allocation_sums_and_ties() {
        assert_eq!(allocate(100, &[1, 1, 1]), vec![34, 33, 33]);
        assert_eq!(allocate(10, &[1, 1]), vec![5, 5]);
        assert_eq!(allocate(1, &[1, 1, 1]), vec![1, 0, 0]);
        assert_eq!(allocate(0, &[1, 2]), vec![0, 0]);
        assert!(allocate(5, &[]).is_empty());
        assert_eq!(allocate(7, &[1]), vec![7]);
    }

    #[test]
    fn allocation_manual_weights() {
        assert_eq!(allocate(1000, &[300, 700]), vec![300, 700]);
        // weights that do not sum to the amount still allocate the full amount
        assert_eq!(allocate(1000, &[1, 3]), vec![250, 750]);
        let parts = allocate(1001, &[1, 2, 4]);
        assert_eq!(parts.iter().sum::<i64>(), 1001);
        assert_eq!(parts, vec![143, 286, 572]);
    }

    #[test]
    fn allocation_all_zero_weights_falls_back_to_equal() {
        assert_eq!(allocate(100, &[0, 0, 0]), vec![34, 33, 33]);
        assert_eq!(gift_weights("manual", &[None, Some(0)]), vec![0, 0]);
    }

    #[test]
    fn allocation_handles_huge_values_without_overflow() {
        let amount = 100_000_000_000i64 * 50;
        let parts = allocate(amount, &[100_000_000_000, 100_000_000_000, 100_000_000_000]);
        assert_eq!(parts.iter().sum::<i64>(), amount);
        let neg = allocate(-101, &[1, 1]);
        assert_eq!(neg, vec![-51, -50]);
    }

    #[test]
    fn gift_money_by_status() {
        let idea = gift_money(&gf("idea", "unpaid", Some(10000), None, Some(500), None));
        assert_eq!(
            (idea.planned, idea.committed, idea.expected),
            (10500, 0, 10500)
        );
        let ordered = gift_money(&gf(
            "ordered",
            "paid",
            Some(10000),
            Some(9000),
            Some(500),
            None,
        ));
        assert_eq!(
            (
                ordered.planned,
                ordered.committed,
                ordered.paid,
                ordered.expected
            ),
            (0, 9500, 9500, 9500)
        );
        assert_eq!(ordered.net_paid, 9500);
    }

    #[test]
    fn cancelled_and_returned_count_only_real_money() {
        let unpaid = gift_money(&gf("cancelled", "unpaid", Some(5000), None, None, None));
        assert_eq!(unpaid.expected, 0);
        assert_eq!(unpaid.planned + unpaid.committed, 0);
        let returned = gift_money(&gf(
            "returned",
            "refunded",
            None,
            Some(8000),
            Some(200),
            Some(8000),
        ));
        assert_eq!(
            (
                returned.paid,
                returned.refunded,
                returned.net_paid,
                returned.expected
            ),
            (8200, 8000, 200, 200)
        );
        let full = gift_money(&gf(
            "returned",
            "refunded",
            None,
            Some(8000),
            None,
            Some(8000),
        ));
        assert_eq!(full.expected, 0);
    }

    #[test]
    fn partial_refund_on_active_gift_keeps_expected() {
        let m = gift_money(&gf(
            "given",
            "refunded",
            None,
            Some(10000),
            None,
            Some(2500),
        ));
        assert_eq!(
            (m.paid, m.refunded, m.net_paid, m.expected),
            (10000, 2500, 7500, 10000)
        );
    }

    #[test]
    fn price_falls_back_to_estimate() {
        assert_eq!(
            gift_total(&gf("idea", "unpaid", Some(100), Some(0), None, None)),
            0
        );
        assert_eq!(
            gift_total(&gf("idea", "unpaid", Some(100), None, Some(50), None)),
            150
        );
        assert_eq!(gift_total(&gf("idea", "unpaid", None, None, None, None)), 0);
    }

    #[test]
    fn allocated_money_sums_to_whole_for_every_field() {
        let m = gift_money(&gf(
            "returned",
            "refunded",
            None,
            Some(10001),
            Some(1),
            Some(7777),
        ));
        for weights in [vec![1, 1, 1], vec![5, 0, 2], vec![0, 0, 0]] {
            let parts = allocate_money(&m, false, &weights);
            let mut sum = Money::default();
            for p in &parts {
                sum += *p;
            }
            assert_eq!(sum, m, "weights {weights:?}");
        }
        let active = gift_money(&gf("ordered", "paid", None, Some(9999), None, Some(1)));
        let parts = allocate_money(&active, true, &[1, 1]);
        let mut sum = Money::default();
        for p in &parts {
            sum += *p;
        }
        assert_eq!(sum, active);
    }

    #[test]
    fn budget_line_semantics() {
        let m = Money {
            expected: 12000,
            ..Money::default()
        };
        let l = budget_line(m, Some(10000));
        assert_eq!((l.remaining, l.over_budget), (Some(-2000), true));
        let l = budget_line(m, Some(12000));
        assert!(!l.over_budget);
        let l = budget_line(m, None);
        assert_eq!((l.remaining, l.over_budget), (None, false));
    }
}
