//! Numerical sampler. A score callback is invoked once per requested word.
use crate::{kernels::rcs, random::Mt};
use anyhow::{ensure, Context, Result};
use num::{BigUint as U, Zero};
fn coin(r: &mut Mt, a: &U, b: &U) -> bool {
    let left = a << 53usize;
    let right = b * r.roll();
    if left <= right {
        return false;
    }
    let gap = left - right;
    gap >= *b || r.range(b) < gap
}

pub fn sample(
    size: u64,
    seed: u128,
    count: usize,
    mut score: impl FnMut(u32) -> Result<f64>,
) -> Result<(Vec<u32>, Vec<f64>)> {
    ensure!(
        size.is_power_of_two() && (2..=1 << 32).contains(&size) && (1..=4096).contains(&count),
        "invalid sample dimensions"
    );
    let width = size.ilog2();
    let budget = (16 * (count + width as usize)).min(size as usize);
    let mut deck = vec![0; budget];
    let (mut marks, mut event, mut replace) = (
        Mt::new(seed),
        Mt::new(seed ^ (1 << 64)),
        Mt::new(seed ^ (2 << 64)),
    );
    let (mut out, mut selected) = (vec![0; count], vec![0.; count]);
    let (mut done, mut used, mut cursor, mut i) = (0, 0, 0, 0);
    let (mut sum, mut scale) = (U::ZERO, 0u32);
    let mut cap = U::from(8u8);
    let mut fixed = vec![false; count];
    let mut pending = count;
    while i < size {
        let r = size - i;
        if i == budget as u64 {
            let bound = &sum + &cap * r;
            pending = count - done;
            for x in &mut fixed[done..] {
                if !sum.is_zero() && event.range(&bound) < sum {
                    *x = true;
                    pending -= 1
                }
            }
            if pending == 0 {
                break;
            }
        }
        let prefix = i < budget as u64;
        let word = if prefix {
            if !sum.is_zero() && coin(&mut event, &sum, &(&sum + &cap * r)) {
                done += 1;
                if done == count {
                    break;
                }
                continue;
            }
            let mut slot = marks.bits(width);
            if (slot as u64) < i {
                slot = (i as usize + marks.small(r as usize)) as u32
            }
            rcs::choose(&mut deck, &mut used, i as u32, slot).context("invalid permutation")?
        } else {
            rcs::suffix(&deck[..used], &mut cursor, i as u32)
        };
        i += 1;
        let p = score(word)?;
        ensure!(p.is_finite() && p >= 0., "invalid weight");
        let (num, den) = super::ratio(p.min(8.));
        if den > scale {
            sum <<= den - scale;
            scale = den;
            cap = U::from(8u8) << scale;
        }
        let a = num << (scale - den);
        if prefix {
            if coin(&mut marks, &a, &cap) {
                out[done] = word;
                selected[done] = p;
                done += 1;
                if done == count {
                    break;
                }
            }
            sum += &a;
            if !a.is_zero() {
                for j in done..count {
                    if replace.range(&sum) < a {
                        out[j] = word;
                        selected[j] = p
                    }
                }
            }
        } else {
            if sum.is_zero() && a.is_zero() {
                continue;
            }
            let before = &sum + &cap * r;
            let fresh = &a * &before;
            let resolved = &fresh + &sum * (&cap - &a);
            let bound = &cap * r * (before + &a - &cap);
            for j in done..count {
                if fixed[j] {
                    continue;
                }
                let draw = event.range(&bound);
                if draw < resolved {
                    if draw < fresh {
                        out[j] = word;
                        selected[j] = p
                    }
                    pending -= 1;
                    fixed[j] = true;
                } else if !a.is_zero() && (sum.is_zero() || replace.range(&(&sum + &a)) < a) {
                    out[j] = word;
                    selected[j] = p
                }
            }
            if pending == 0 {
                break;
            }
            sum += a;
        }
    }
    ensure!(
        (done == count || pending == 0 || i == size && !sum.is_zero()),
        "incomplete sample"
    );
    Ok((out, selected))
}
