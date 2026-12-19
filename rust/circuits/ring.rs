//! Sample repeated pair and cycle motifs by equal-mass multiplicity.
//! Only one row of the triangular distribution is resident.
use crate::random::Mt;
use num::{BigUint as U, One};
use serde_json::{json, Value};

fn binomial(n: usize, k: usize) -> U {
    (0..k.min(n - k)).fold(U::one(), |v, i| v * (n - i) / (i + 1))
}
fn choose(n: usize, mut k: usize, r: &mut Mt) -> Vec<bool> {
    (0..n)
        .map(|i| {
            if k > 0 && (k == n - i || r.small(n - i) < k) {
                k -= 1;
                true
            } else {
                false
            }
        })
        .collect()
}
fn powers(n: usize, (low, high): (u32, u32)) -> Vec<U> {
    let mut v = vec![U::from(low).pow(n as u32)];
    for i in 0..n {
        v.push(&v[i] / low * high)
    }
    v
}

pub fn draw(n: usize, cycle: bool, count: usize, r: &mut Mt) -> (Vec<U>, Value) {
    // Squared two-path Gaussian amplitudes for a fixed equal/unequal
    // pair of controls. Complementing the controls swaps the two leaves.
    let (same, diff) = if cycle {
        ((422825, 448425), (416169, 455081))
    } else {
        ((4869, 5381), (4869, 5381))
    };
    let m = n / 2;
    let cap = U::from(2 * (same.0 + same.1)).pow(m as u32) << 3usize;
    let mut order: Vec<_> = (0..=if cycle { m } else { 0 }).step_by(2).collect();
    order.sort_by_key(|&j| m.abs_diff(2 * j));
    let (mut peak, mut groups, mut updates) = (0, 0, 0);
    let (mut mass, mut clipped) = (U::ZERO, U::ZERO);
    let mut slots = vec![(0, 0, 0); count];
    for t in order {
        let raw = powers(t, diff);
        let (mut sums, mut counts, mut ways) = (vec![U::ZERO], vec![U::ZERO], U::one());
        for (i, x) in raw.iter().enumerate() {
            sums.push(&sums[i] + &ways * x);
            counts.push(&counts[i] + &ways);
            ways = ways * (t - i) / (i + 1);
        }
        let mut copies = if cycle {
            binomial(m, t) * 2u32
        } else {
            U::one() << m
        };
        let (mut total, mut row) = (U::ZERO, vec![]);
        for (a, x) in powers(m - t, same).into_iter().enumerate() {
            let base = x << n;
            let bound = &cap / &base;
            let cut = raw.partition_point(|x| x <= &bound);
            let low = &base * &sums[cut];
            let high = &counts[t + 1] - &counts[cut];
            clipped += &high * &copies;
            total += &copies * (&low + &cap * &high);
            row.push((total.clone(), base, copies.clone(), cut, low));
            copies = copies * (m - t - a) / (a + 1);
        }
        groups += row.len();
        peak = peak.max(2 * row.len() + 3 * t + 5);
        mass += &total;
        for slot in &mut slots {
            let rank = r.range(&mass);
            if rank >= total {
                continue;
            }
            let a = row.partition_point(|x| x.0 <= rank);
            let (_, base, copies, cut, low) = &row[a];
            let p = if a == 0 { rank } else { rank - &row[a - 1].0 } / copies;
            let b = if p < *low {
                let target = p / base;
                sums[..=*cut].partition_point(|x| x <= &target) - 1
            } else {
                let target = &counts[*cut] + (p - low) / &cap;
                counts.partition_point(|x| x <= &target) - 1
            };
            *slot = (t, a, b);
            updates += 1;
        }
    }
    let mut out = vec![];
    for (t, a, b) in slots {
        let flips = choose(m, t, r);
        let positions = [choose(m - t, a, r), choose(t, b, r)];
        let mut at = [0; 2];
        let mut bit = cycle && r.bits(1) != 0;
        let mut word = U::ZERO;
        for (i, change) in flips.into_iter().enumerate() {
            if !cycle {
                bit = r.bits(1) != 0
            }
            let leaf = if cycle { (i + m - 1) % m } else { i };
            let j = usize::from(change);
            let x = !change ^ bit ^ !positions[j][at[j]];
            at[j] += 1;
            word.set_bit((n - 1 - leaf) as u64, bit);
            word.set_bit(leaf as u64, x);
            bit ^= change;
        }
        out.push(word)
    }
    (
        out,
        json!({"method":if cycle{"cycle"}else{"pairs"},"calls":0,"paths":0,"cells":peak,"groups":groups,"updates":updates,"clipped":clipped.to_string()}),
    )
}
