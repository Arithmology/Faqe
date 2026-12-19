use crate::random::Mt;
use anyhow::{ensure, Result};
use num::{BigInt as I, BigUint as U, Complex, Integer, One, Zero};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
pub mod archive;
mod contraction;
mod phase;
mod ring;
mod sampler;

#[derive(Debug, Deserialize, Clone)]
#[serde(untagged, deny_unknown_fields)]
pub enum Gate {
    Transfer { q: usize, a: [f64; 2], b: [f64; 2] },
    Parity { q: usize, other: usize, d: [f64; 2] },
}

type Z = Complex<I>;
fn norm(z: &Z) -> U {
    z.norm_sqr().into_parts().1
}
fn ratio(v: f64) -> (U, u32) {
    if v == 0. {
        return (U::ZERO, 0);
    }
    let bits = v.abs().to_bits();
    let exp = (bits >> 52) as i32;
    let m = (bits & ((1 << 52) - 1)) | if exp == 0 { 0 } else { 1 << 52 };
    let d = 1075 - exp.max(1);
    let common = d.min(m.trailing_zeros() as i32);
    let x = if common < 0 {
        U::from(m) << (-common as u32)
    } else {
        U::from(m >> common)
    };
    (x, (d - common) as u32)
}
fn coefficients<const L: usize>(values: [[f64; 2]; L]) -> Result<[Z; L]> {
    ensure!(
        values.iter().flatten().all(|v| v.abs() <= 1e100),
        "invalid coefficient"
    );
    let terms = values.map(|pair| pair.map(|x| (x < 0., ratio(x))));
    let d = terms
        .iter()
        .flatten()
        .map(|(_, (_, d))| *d)
        .max()
        .unwrap_or(0);
    let mut gcd = I::ZERO;
    let scaled = terms.map(|pair| {
        pair.map(|(neg, (x, exp))| {
            let v = I::from(x << (d - exp));
            gcd = gcd.gcd(&v);
            if neg {
                -v
            } else {
                v
            }
        })
    });
    ensure!(!gcd.is_zero(), "zero gate");
    Ok(scaled.map(|[a, b]| Z::new(a / &gcd, b / &gcd)))
}

struct Factor {
    axes: Vec<usize>,
    table: Vec<Z>,
}
type Port = (Option<usize>, bool);
fn factor(ports: &[Port], table: &[Z]) -> Factor {
    let axes: Vec<_> = ports.iter().filter_map(|p| p.0).collect();
    let table = (0..1 << axes.len())
        .map(|i: usize| {
            let (mut key, mut j) = (0, 0);
            for &(variable, flip) in ports {
                let mut bit = usize::from(flip);
                if variable.is_some() {
                    bit ^= (i >> j) & 1;
                    j += 1
                }
                key = key * 2 + bit;
            }
            table[key].clone()
        })
        .collect();
    Factor { axes, table }
}
struct Network {
    n: usize,
    nv: usize,
    factors: Vec<Factor>,
    fixed: U,
    outputs: Vec<(usize, usize)>,
    z: U,
}
fn prepare(n: usize, gates: &[Gate]) -> Result<Network> {
    let mut state = vec![(None, false); n];
    let (mut nv, mut factors, mut z) = (0, vec![], U::one());
    for gate in gates {
        match *gate {
            Gate::Transfer { q, a, b } => {
                ensure!(q < n, "invalid wire");
                let [a, b] = coefficients([a, b])?;
                z *= norm(&a) + norm(&b);
                if a.is_zero() || b.is_zero() {
                    let flip = a.is_zero();
                    let v = if flip { b } else { a };
                    let t = if flip { -v.conj() } else { v.conj() };
                    factors.push(factor(&[state[q]], &[v, t]));
                    state[q].1 ^= flip;
                } else {
                    let next = (Some(nv), false);
                    nv += 1;
                    factors.push(factor(
                        &[next, state[q]],
                        &[a.clone(), -b.conj(), b, a.conj()],
                    ));
                    state[q] = next;
                }
            }
            Gate::Parity { q, other, d } => {
                ensure!(q < n && other < n && q != other, "invalid parity gate");
                let [d] = coefficients([d])?;
                z *= norm(&d);
                factors.push(factor(
                    &[state[q], state[other]],
                    &[d.clone(), d.conj(), d.conj(), d],
                ));
            }
        }
    }
    let (mut fixed, mut outputs) = (U::ZERO, vec![]);
    for (q, (v, flip)) in state.into_iter().enumerate() {
        fixed.set_bit(q as u64, flip);
        if let Some(i) = v {
            outputs.push((i, q))
        }
    }
    Ok(Network {
        n,
        nv,
        factors,
        fixed,
        outputs,
        z,
    })
}

fn hit(r: &mut Mt, a: &U, b: &U) -> bool {
    a == b || (!a.is_zero() && r.range(b) < *a)
}

// Draw a bounded Fisher-Yates prefix, then traverse the untouched suffix.
// Reservoir slots stay provisional until their full residual mass is known.
fn draw(
    n: usize,
    k: usize,
    free: usize,
    z: &U,
    r: &mut Mt,
    mut score: impl FnMut(&U) -> (U, U),
) -> Result<(Vec<U>, Value)> {
    let size = U::one() << free;
    let budget = (16 * (n + k)).min(1usize.checked_shl(free as u32).unwrap_or(usize::MAX));
    let cap = z << 3usize;
    let (mut total, mut done, mut peak, mut swaps) = (U::ZERO, 0, 0, HashMap::new());
    let mut slots = vec![U::ZERO; k];
    let mut fixed = vec![false; k];
    let mut i = U::ZERO;
    let mut pending = k;
    while i < size {
        let remaining = &size - &i;
        let prefix = i < U::from(budget);
        if i == U::from(budget) {
            pending = k - done;
            let bound = &total + &cap * &remaining;
            for x in &mut fixed[done..] {
                if hit(r, &total, &bound) {
                    *x = true;
                    pending -= 1
                }
            }
            if pending == 0 {
                break;
            }
        }
        if prefix && hit(r, &total, &(&total + &cap * &remaining)) {
            done += 1;
            if done == k {
                break;
            }
            continue;
        }
        let front = swaps.remove(&i).unwrap_or_else(|| i.clone());
        let index = if prefix {
            let pos = &i + r.range(&remaining);
            if pos != i {
                swaps.insert(pos.clone(), front).unwrap_or(pos)
            } else {
                front
            }
        } else {
            front
        };
        peak = peak.max(swaps.len());
        let (word, mass) = score(&(&index ^ (&index >> 1usize)));
        let a = (mass << n).min(cap.clone());
        i += 1u32;
        if prefix {
            if hit(r, &a, &cap) {
                slots[done] = word.clone();
                done += 1;
                if done == k {
                    break;
                }
            }
            total += &a;
            if !a.is_zero() {
                for v in &mut slots[done..] {
                    if hit(r, &a, &total) {
                        v.clone_from(&word)
                    }
                }
            }
        } else if !total.is_zero() || !a.is_zero() {
            let before = &total + &cap * &remaining;
            let fresh = &a * &before;
            let threshold = &fresh + &total * (&cap - &a);
            let scale = remaining * &cap * (before + &a - &cap);
            for j in done..k {
                if fixed[j] {
                    continue;
                }
                let draw = r.range(&scale);
                if draw < threshold {
                    if draw < fresh {
                        slots[j].clone_from(&word)
                    }
                    fixed[j] = true;
                    pending -= 1;
                } else if !a.is_zero() && hit(r, &a, &(&total + &a)) {
                    slots[j].clone_from(&word)
                }
            }
            total += a;
            if pending == 0 {
                break;
            }
        }
    }
    ensure!(
        done == k || pending == 0 || i == size && !total.is_zero(),
        "invalid normalization"
    );
    Ok((
        slots,
        json!({"budget":budget,"peak":peak,"calls":i.to_u64_digits().first().copied().unwrap_or(0)}),
    ))
}

pub fn solve(
    n: usize,
    family: &str,
    gates: &[Gate],
    shots: usize,
    seed: u64,
    cells: usize,
) -> Result<Value> {
    ensure!(
        (1..=512).contains(&n) && gates.len() <= 5000 && cells <= 65536,
        "invalid circuit bounds"
    );
    ensure!(
        family == "custom" || gates.is_empty(),
        "gates require custom family"
    );
    let mut r = Mt::new(seed as u128);
    let (words, stats) = match family {
        "pairs" | "cycle" => {
            ensure!(
                n % 2 == 0 && (family != "cycle" || n >= 4),
                "invalid pair/cycle width"
            );
            if cells >= 5 * (n / 2) + 8 {
                ring::draw(n, family == "cycle", shots, &mut r)
            } else {
                // Preserve the exact low-workspace route when a complete
                // multiplicity row does not fit the caller's cell limit.
                let mut ops = Vec::new();
                for q in 0..n {
                    ops.push(Gate::Transfer {
                        q,
                        a: [1., 0.],
                        b: [0., 1.],
                    })
                }
                for q in 0..n / 2 {
                    ops.push(Gate::Parity {
                        q,
                        other: n - 1 - q,
                        d: [2., 1.],
                    })
                }
                if family == "cycle" {
                    for q in 0..n {
                        ops.push(Gate::Transfer {
                            q,
                            a: [1., 0.],
                            b: [0., 0.],
                        })
                    }
                    for q in 0..n / 2 {
                        ops.push(Gate::Parity {
                            q,
                            other: n - 1 - (q + 1) % (n / 2),
                            d: [6., 7.],
                        })
                    }
                }
                for q in 0..n {
                    ops.push(if q < n / 2 {
                        Gate::Transfer {
                            q,
                            a: [32., 0.],
                            b: [1., 0.],
                        }
                    } else {
                        Gate::Transfer {
                            q,
                            a: [1., 0.],
                            b: [0., 0.],
                        }
                    })
                }
                return solve(n, "custom", &ops, shots, seed, cells);
            }
        }
        "clique" => {
            let free = if n % 2 == 0 { 1 } else { n - 1 };
            let words = (0..shots)
                .map(|_| {
                    let mut v = r.int(free as u32);
                    if n % 2 == 0 {
                        if !v.is_zero() {
                            v = (U::one() << n) - 1u32
                        }
                    } else {
                        v.set_bit(n as u64 - 1, v.count_ones() % 2 == 0)
                    }
                    v
                })
                .collect();
            (
                words,
                json!({"calls":0,"paths":0,"cells":0,"method":"phase","defect":0,"hidden":n,"free":free,"nullity":n-free}),
            )
        }
        "custom" => {
            let network = prepare(n, gates)?;
            if let Some(p) = phase::reduce(&network) {
                p.draw(&network, shots, &mut r)?
            } else {
                contraction::contract(network, shots, &mut r, cells)?
            }
        }
        _ => anyhow::bail!("unknown circuit family"),
    };
    let mut counts = BTreeMap::new();
    for x in words {
        *counts.entry(format!("{x:0n$b}")).or_insert(0usize) += 1
    }
    Ok(json!({"counts":counts,"stats":stats,"distribution":"normalized min(2^n P, 8)"}))
}
