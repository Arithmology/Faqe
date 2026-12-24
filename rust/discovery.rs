use crate::{kernels, random::Pcg};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

fn width(n: usize) -> Result<usize> {
    ensure!(
        n.is_power_of_two() && (2..=4096).contains(&n),
        "expected 2 to 4096 entries in a power-of-two table"
    );
    Ok(n.ilog2() as usize)
}

pub fn polynomial(mut table: Vec<u8>, degree: usize) -> Result<Value> {
    let n = width(table.len())?;
    ensure!(
        (1..=4).contains(&degree) && kernels::polynomial_learning::transform(&mut table),
        "invalid degree"
    );
    let mut terms = vec![];
    for (i, c) in table.into_iter().enumerate() {
        if c != 0 {
            ensure!(
                c == 1 && i.count_ones() <= degree as u32,
                "invalid Boolean table or degree"
            );
            terms.push(i)
        }
    }
    let (mut queries, mut choose) = (0, 1);
    for j in 0..n.min(degree) {
        queries += choose << j;
        choose = choose * (n - j) / (j + 1)
    }
    Ok(json!({"terms":terms,"phase_queries":queries,"constant_reads":1}))
}

pub(crate) fn period(n: usize, samples: &[u32]) -> Option<u32> {
    let mut pivots = [0u32; 12];
    let mut rank = 0;
    for &word in samples {
        let mut x = word;
        while x != 0 {
            let j = x.ilog2() as usize;
            if pivots[j] == 0 {
                pivots[j] = x;
                rank += 1;
                break;
            }
            x ^= pivots[j];
        }
        if rank == n {
            return Some(0);
        }
    }
    if rank + 1 != n {
        return None;
    }
    let mut mask = 0;
    for (j, &v) in pivots[..n].iter().enumerate() {
        if v == 0 || (v & mask).count_ones() % 2 != 0 {
            mask |= 1 << j
        }
    }
    Some(mask)
}

pub fn simon(table: &[u32], shots: usize, seed: u64) -> Result<Value> {
    let n = width(table.len())?;
    let p = table
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, x)| **x == table[0])
        .map_or(0, |(i, _)| i);
    let pivot = p & p.wrapping_neg();
    let mut seen = HashSet::with_capacity(table.len() >> usize::from(p != 0));
    for (i, &label) in table.iter().enumerate() {
        if i & pivot == 0 {
            ensure!(
                seen.insert(label) && table[i ^ p] == label,
                "invalid Simon promise"
            )
        }
    }
    let mut rng = Pcg::new(seed);
    let samples = (0..shots)
        .map(|_| kernels::simon::word((rng.uniform() * seen.len() as f64) as u32, p as u32))
        .collect::<Vec<_>>();
    let result = period(n, &samples).filter(|&x| table[x as usize] == table[0]);
    Ok(json!({"period":result,"samples":samples,"oracle_queries":shots}))
}

pub fn group(table: &[u8], shots: usize, seed: u64) -> Result<Value> {
    let n = width(table.len())?;
    ensure!((1..=128).contains(&shots), "invalid shots");
    let mask = kernels::group_testing::mask(table).context("not a pooled OR table")?;
    let mut rng = Pcg::new(seed);
    let mut remaining = table.len() - 1;
    let (mut pool, mut used, mut checks) = (remaining, 0, 0);
    while used < shots {
        used += 1;
        let x = kernels::group_testing::draw(mask & pool as u16, rng.uniform()) as usize;
        if x != 0 {
            remaining &= !x;
            pool = remaining
        } else {
            pool &= rng.pool(table.len());
            if pool == 0 {
                pool = remaining
            }
            checks += 1;
            if table[pool] == 0 {
                pool = remaining
            }
        }
        checks += 1;
        if table[remaining] == 0 {
            break;
        }
    }
    let items = (0..n)
        .filter(|i| remaining >> i & 1 == 0)
        .collect::<Vec<_>>();
    Ok(
        json!({"items":items,"complete":table[remaining]==0,"phase_queries":used,"pool_checks":checks}),
    )
}

pub fn amplitude(a: &[f64], good: &[usize], bits: u32) -> Result<Value> {
    width(a.len())?;
    ensure!(
        (1..=12).contains(&bits) && good.len() <= a.len(),
        "invalid readout"
    );
    let mut mask = vec![false; a.len()];
    for &i in good {
        ensure!(i < a.len() && !mask[i], "invalid good indices");
        mask[i] = true
    }
    let mut max = [0f64; 2];
    for (&x, &b) in a.iter().zip(&mask) {
        ensure!(x.abs() <= 1e100, "invalid amplitude");
        max[b as usize] = max[b as usize].max(x.abs())
    }
    ensure!(max != [0., 0.], "zero state");
    let mut norm = [0.; 2];
    let mut err = [0.; 2];
    for (&x, &b) in a.iter().zip(mask.iter()) {
        let i = b as usize;
        if x != 0. {
            let y = (x / max[i]).powi(2) - err[i];
            let z = norm[i] + y;
            err[i] = (z - norm[i]) - y;
            norm[i] = z
        }
    }
    let n = 1usize << bits;
    let t = n as f64 * ((norm[1].sqrt() * max[1]).atan2(norm[0].sqrt() * max[0]) / PI);
    let offset = t - t.round_ties_even();
    let num = (PI * offset).sin() / n as f64;
    let (mut values, mut mass) = (Vec::with_capacity(n / 2 + 1), Vec::with_capacity(n / 2 + 1));
    let mut best = 0;
    for k in 0..=n / 2 {
        values.push((PI / n as f64 * k as f64).sin().powi(2));
        let p = if offset.abs() < 1e-14 {
            f64::from(k == t.round() as usize)
        } else {
            kernels::amplitude_estimation::mass(k, n, t, num, f64::sin)
        };
        mass.push(p);
        if mass[k] > mass[best] {
            best = k
        }
    }
    // The most likely value is never further than this from the exact probability. See
    // docs/algorithms/amplitude_estimation.md.
    let bound = PI / (2 * n) as f64;
    Ok(
        json!({"values":values,"probabilities":mass,"grover_steps":n-1,"estimate":values[best],"error_bound":bound}),
    )
}

// Clause states are ordered. Reflection shapes are unordered. Build both
// DAGs lazily, then evaluate series only along the chosen descent.
type Mask = [u64; 16];
struct Walk {
    n: usize,
    steps: usize,
    sat: [[Mask; 2]; 12],
    ends: [Mask; 13],
    states: HashMap<(usize, Mask), usize>,
    nodes: Vec<(usize, [usize; 2])>,
    shapes: HashMap<[usize; 2], usize>,
    pairs: Vec<[usize; 2]>,
    sizes: Vec<usize>,
    series: HashMap<usize, Vec<u8>>,
    probabilities: HashMap<(usize, usize), f64>,
}
impl Walk {
    fn build(&mut self, depth: usize, pending: Mask) -> usize {
        if pending
            .iter()
            .zip(self.ends[depth])
            .any(|(&x, y)| x & y != 0)
        {
            return 0;
        }
        if depth == self.n {
            return 1;
        }
        if let Some(&v) = self.states.get(&(depth, pending)) {
            return v;
        }
        let children = [0, 1].map(|b| {
            self.build(
                depth + 1,
                std::array::from_fn(|i| pending[i] & !self.sat[depth][b][i]),
            )
        });
        let mut pair = children.map(|j| self.nodes[j].0);
        pair.sort_unstable();
        let shape = *self.shapes.entry(pair).or_insert_with(|| {
            let i = self.sizes.len();
            self.sizes
                .push(1 + self.sizes[pair[0]] + self.sizes[pair[1]]);
            self.pairs.push(pair);
            i
        });
        let i = self.nodes.len();
        self.nodes.push((shape, children));
        self.states.insert((depth, pending), i);
        i
    }
    fn response(&mut self, id: usize, weight: usize) -> Result<Vec<u8>> {
        let mut out = vec![0; 8 * self.steps];
        if id < 2 {
            for (i, v) in out.chunks_exact_mut(8).enumerate() {
                let x: f64 = if i == 0 {
                    1.
                } else if id == 0 && i % 2 == 1 {
                    -2.
                } else {
                    2.
                };
                v.copy_from_slice(&x.to_ne_bytes());
            }
        } else {
            let [a, b] = self.pairs[id];
            for j in [a, b] {
                if !self.series.contains_key(&j) {
                    let v = self.response(j, 1)?;
                    self.series.insert(j, v);
                }
            }
            ensure!(
                kernels::backtracking::response(
                    &self.series[&a],
                    &self.series[&b],
                    weight as u32,
                    &mut out
                ),
                "invalid reflection"
            );
        }
        Ok(out)
    }
    fn probability(&mut self, id: usize, depth: usize) -> Result<f64> {
        if id < 2 {
            return Ok(id as f64);
        }
        if self.steps == 2 {
            return Ok(1. - 1. / (1 + 2 * depth) as f64);
        }
        if let Some(&p) = self.probabilities.get(&(id, depth)) {
            return Ok(p);
        }
        let owned;
        let row = if depth == 1 {
            if !self.series.contains_key(&id) {
                let v = self.response(id, 1)?;
                self.series.insert(id, v);
            }
            &self.series[&id]
        } else {
            owned = self.response(id, depth)?;
            &owned
        };
        let p = row
            .chunks_exact(8)
            .enumerate()
            .map(|(i, b)| f64::from_ne_bytes(b.try_into().unwrap()) * (self.steps - i) as f64)
            .sum::<f64>()
            / (self.steps * self.steps) as f64;
        ensure!(
            (-1e-10..=1. + 1e-10).contains(&p),
            "invalid walk probability"
        );
        let p = p.clamp(0., 1.);
        self.probabilities.insert((id, depth), p);
        Ok(p)
    }
}
pub fn backtracking(n: usize, clauses: &[Vec<i64>], bits: u32) -> Result<Value> {
    ensure!(
        (1..=12).contains(&n) && (1..=9).contains(&bits) && clauses.len() <= 1024,
        "invalid search size"
    );
    let mut w = Walk {
        n,
        steps: 1 << bits,
        sat: [[[0; 16]; 2]; 12],
        ends: [[0; 16]; 13],
        states: HashMap::new(),
        nodes: vec![(0, [0, 0]), (1, [0, 0])],
        shapes: HashMap::new(),
        pairs: vec![[0, 0]; 2],
        sizes: vec![1, 1],
        series: HashMap::new(),
        probabilities: HashMap::new(),
    };
    let mut pending = [0u64; 16];
    for (i, clause) in clauses.iter().enumerate() {
        ensure!(clause.len() <= 24, "clause too long");
        let mut last = 0;
        let bit = 1 << (i % 64);
        pending[i / 64] |= bit;
        for &v in clause {
            let q = v.unsigned_abs() as usize;
            ensure!((1..=n).contains(&q), "invalid literal");
            last = last.max(q);
            w.sat[q - 1][usize::from(v > 0)][i / 64] |= bit;
        }
        w.ends[last][i / 64] |= bit;
    }
    let mut cur = w.build(0, pending);
    let root = w.nodes[cur].0;
    let p = w.probability(root, n)?;
    let mut branch = vec![];
    let mut value = 0usize;
    while w.nodes[cur].0 >= 2 {
        let depth = branch.len();
        let children = w.nodes[cur].1;
        let [a, b] = children.map(|i| w.nodes[i].0);
        let x = w.probability(a, n - depth - 1)?;
        let y = w.probability(b, n - depth - 1)?;
        let side = usize::from(y - x > 1e-12);
        branch.push([x, y]);
        value |= side << depth;
        cur = children[side];
    }
    Ok(
        json!({"status":if cur==1{"found"}else{"unknown"},"assignment":(cur==1).then_some(value),"zero_phase_probability":p,"branches":branch,"nodes":w.sizes[root]}),
    )
}

/// The walk's assignment. If it finds none, try them all, so that the answer is always settled.
pub fn decide(n: usize, clauses: &[Vec<i64>], bits: u32) -> Result<Value> {
    let mut out = backtracking(n, clauses, bits)?;
    if out["assignment"].is_null() {
        // The variables that each clause wants false, then those it wants true.
        let wanted: Vec<_> = clauses
            .iter()
            .map(|clause| {
                let mut masks = [0u64; 2];
                for &v in clause {
                    masks[usize::from(v > 0)] |= 1 << (v.unsigned_abs() - 1);
                }
                masks
            })
            .collect();
        let works = |x: &u64| wanted.iter().all(|[no, yes]| !x & no | x & yes != 0);
        let first = (0..1u64 << n).find(works);
        out["status"] = json!(if first.is_some() { "found" } else { "none" });
        out["assignment"] = json!(first);
    }
    Ok(out)
}
