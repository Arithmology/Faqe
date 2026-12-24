//! Best packings by branch and bound, with prices as proof. See docs/algorithms/knapsack.md.
use super::{dot, Pack};
use crate::kernels::knapsack::{gain, spend};
use std::cmp::Reverse;

// Bounds are integers in units of 2⁻⁶⁰, so every comparison is exact. The prices of all
// capacities together stay below the value of all items, so no sum exceeds 2¹¹⁰.
const SHIFT: u32 = 60;
// Capacities read, which bounds the time. Every branch counts as at least eight.
const READS: usize = 1 << 25;

// Prices per unit that make the bound low. The bound is convex in them, so follow its slope
// and take shorter steps once it stops falling. It never falls below a value in reach.
fn low(pack: &Pack, items: &[usize], reach: f64) -> Vec<f64> {
    let m = pack.capacity.len();
    let shares: Vec<Vec<f64>> = items
        .iter()
        .map(|&j| {
            let full = pack.weights.iter().zip(pack.capacity);
            full.map(|(w, &c)| w[j] as f64 / c as f64).collect()
        })
        .collect();
    // Prices of each whole capacity, and the best so far.
    let mut y = vec![0.; m];
    let mut best = (f64::INFINITY, y.clone());
    let (mut step, mut stale) = (2., 0);
    for _ in 0..4000.min((1 << 28) / (m * items.len().max(1))) {
        let mut slope = vec![1.; m];
        let mut bound: f64 = y.iter().sum();
        for (&j, share) in items.iter().zip(&shares) {
            let price: f64 = share.iter().zip(&y).map(|(a, b)| a * b).sum();
            let gain = pack.values[j] as f64 - price;
            if gain > 0. {
                bound += gain;
                slope.iter_mut().zip(share).for_each(|(s, a)| *s -= a);
            }
        }
        if bound < best.0 * (1. - 1e-9) {
            best = (bound, y.clone());
            stale = 0;
        } else {
            stale += 1;
        }
        let size: f64 = slope.iter().map(|s| s * s).sum();
        if size == 0. || step < 1e-7 || best.0 < reach + 1. {
            break;
        }
        if stale == 20 {
            step *= 0.7;
            stale = 0;
            y.copy_from_slice(&best.1);
            continue;
        }
        let far = step * (bound - reach) / size;
        for (y, s) in y.iter_mut().zip(&slope) {
            *y = f64::max(*y - far * s, 0.);
        }
    }
    let full = best.1.iter().zip(pack.capacity);
    full.map(|(y, &c)| y / c as f64).collect()
}

struct Search<'a> {
    pack: &'a Pack<'a>,
    // Gain and index of the items, with the largest gain or loss first.
    items: Vec<(i128, usize)>,
    // What is left of each capacity after every choice.
    left: Vec<u64>,
    x: Vec<u8>,
    best: u64,
    answer: &'a mut [u8],
    reads: usize,
}
impl Search<'_> {
    // Settle item k and all after it. No packing that agrees with the earlier choices is
    // worth more than the bound. False if the search takes too long.
    fn visit(&mut self, k: usize, bound: i128, value: u64) -> bool {
        let Some(&(gain, j)) = self.items.get(k) else {
            if value > self.best {
                self.best = value;
                self.answer.copy_from_slice(&self.x);
            }
            return true;
        };
        let m = self.pack.capacity.len();
        for take in [gain > 0, gain <= 0] {
            // The bound assumes the better choice. The other one gives up the difference.
            let lost = if take == (gain > 0) { 0 } else { gain.abs() };
            if bound - lost < i128::from(self.best + 1) << SHIFT {
                break;
            }
            self.reads += m.max(8);
            if self.reads > READS {
                return false;
            }
            let (left, next) = self.left[k * m..].split_at_mut(m);
            next[..m].copy_from_slice(left);
            if take && !spend(&mut next[..m], self.pack.row(j)) {
                continue;
            }
            self.x[j] = u8::from(take);
            let value = value + u64::from(take) * self.pack.values[j];
            if !self.visit(k + 1, bound - lost, value) {
                return false;
            }
        }
        true
    }
}

/// Prices that prove the answer is a best packing. The search replaces it by any better one
/// it finds. None if the search takes too long.
pub(super) fn prove(pack: &Pack, answer: &mut [u8]) -> Option<Vec<f64>> {
    let fits = |&j: &usize| {
        pack.weights
            .iter()
            .zip(pack.capacity)
            .all(|(w, &c)| w[j] <= c)
    };
    let items: Vec<_> = (0..answer.len()).filter(fits).collect();
    let best = dot(answer, pack.values);
    let prices = low(pack, &items, best as f64);
    let whole: Vec<_> = prices
        .iter()
        .map(|p| (p * (1u64 << SHIFT) as f64) as i128)
        .collect();
    let mut items: Vec<_> = items
        .into_iter()
        .map(|j| {
            let value = i128::from(pack.values[j]) << SHIFT;
            (gain(value, &whole, pack.row(j)), j)
        })
        .collect();
    items.sort_by_key(|item| Reverse(item.0.abs()));
    let paid = whole.iter().zip(pack.capacity);
    let bound = paid.map(|(p, &c)| p * i128::from(c)).sum::<i128>()
        + items.iter().map(|item| item.0.max(0)).sum::<i128>();
    let mut search = Search {
        pack,
        left: pack.capacity.repeat(items.len() + 1),
        items,
        x: vec![0; answer.len()],
        best,
        answer,
        reads: 0,
    };
    search.visit(0, bound, 0).then_some(prices)
}
