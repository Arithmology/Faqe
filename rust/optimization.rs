use crate::kernels::knapsack::repair;
use crate::lattice::engine;
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::collections::HashSet;
mod anneal;
mod cliques;
mod conflicts;
pub(crate) mod exact;
mod prices;
pub type Edge = (usize, usize, f64);

fn row(bits: &[u64], n: usize, k: usize) -> impl Iterator<Item = u8> + '_ {
    bits[k / 64 * n..][..n]
        .iter()
        .map(move |v| (v >> (k % 64) & 1) as u8)
}
// Score every candidate and keep the first of the best.
fn largest(bits: &[u64], n: usize, edges: &[Edge], shots: usize) -> (f64, usize) {
    let mut best = f64::NEG_INFINITY;
    let mut index = 0;
    for (b, words) in bits.chunks_exact(n).enumerate() {
        let live = engine::maxcut::active(shots - 64 * b);
        let mut scores = [0.; 64];
        for &(i, j, w) in edges {
            let mut active = (words[i] ^ words[j]) & live;
            while active != 0 {
                scores[active.trailing_zeros() as usize] += w;
                active &= active - 1;
            }
        }
        for (k, &s) in scores.iter().take(shots - b * 64).enumerate() {
            if s > best {
                index = b * 64 + k;
                best = s
            }
        }
    }
    (best, index)
}
pub(crate) fn weight(edges: &[Edge], x: &[u8]) -> f64 {
    let crossing = edges.iter().filter(|e| x[e.0] != x[e.1]);
    crossing.fold(0., |sum, e| sum + e.2)
}
pub fn cut(n: usize, edges: &[Edge], seed: u64, shots: usize, refine: bool) -> Result<Value> {
    ensure!(
        (1..=4096).contains(&n)
            && edges.len() <= 100000
            && edges
                .iter()
                .all(|&(i, j, w)| i < n && j < n && i != j && w.abs() <= 1e100),
        "invalid graph"
    );
    let mut bits = engine::proposals(n, edges, seed, shots, false);
    let (raw, index) = largest(&bits, n, edges, shots);
    let mut answer = row(&bits, n, index).collect::<Vec<_>>();
    let mut proof = None;
    if refine {
        engine::refine(n, edges, shots, &mut bits);
        let (score, index) = largest(&bits, n, edges, shots);
        // Keep the raw answer unless refinement found a strictly larger cut.
        if score > raw {
            answer = row(&bits, n, index).collect();
        }
        proof = exact::cut(n, edges, &mut answer).map(|order| json!({"elimination_order":order}));
        if proof.is_none() {
            anneal::cut(n, edges, seed, &mut answer);
        }
    }
    Ok(json!({"best":weight(edges, &answer),"answer":answer,"proof":proof}))
}
pub fn independent(n: usize, edges: &[(usize, usize)], seed: u64) -> Result<Value> {
    ensure!(
        (1..=4096).contains(&n) && edges.len() <= 100000,
        "invalid graph size"
    );
    let mut near = vec![vec![]; n];
    for &(i, j) in edges {
        ensure!(i < n && j < n && i != j, "invalid edge");
        near[i].push(j);
        near[j].push(i);
    }
    let proposal = engine::draw(n, edges, seed);
    let mut picked = vec![0; n];
    for b in [true, false] {
        for i in 0..n {
            if proposal[i] == b && near[i].iter().all(|&j| picked[j] == 0) {
                picked[i] = 1
            }
        }
    }
    // Few edges suit the elimination, many the search.
    let proof = exact::set(n, edges, &mut picked)
        .map(|order| json!({"elimination_order":order}))
        .or_else(|| {
            cliques::set(near, seed, &mut picked).map(|order| json!({"search_order":order}))
        });
    let answer = (0..n).filter(|&i| picked[i] == 1).collect::<Vec<_>>();
    Ok(json!({"best":answer.len(),"answer":answer,"proof":proof}))
}
fn dot(x: &[u8], amounts: &[u64]) -> u64 {
    x.iter().zip(amounts).map(|(&b, &v)| b as u64 * v).sum()
}
pub struct Pack<'a> {
    values: &'a [u64],
    capacity: &'a [u64],
    weights: &'a [Vec<u64>],
    order: Vec<usize>,
    costs: Vec<u8>,
    edges: Vec<Edge>,
}
impl<'a> Pack<'a> {
    pub fn new(v: &'a [u64], w: &'a [Vec<u64>], b: &'a [u64]) -> Result<Self> {
        let n = v.len();
        let m = b.len();
        ensure!(
            (1..=512).contains(&n)
                && (1..=512).contains(&m)
                && m == w.len()
                && w.iter().all(|r| r.len() == n),
            "invalid knapsack dimensions"
        );
        ensure!(
            !b.contains(&0)
                && v.iter()
                    .chain(b)
                    .chain(w.iter().flatten())
                    .all(|&x| x <= 1_000_000_000_000),
            "invalid amounts"
        );
        let mut costs = Vec::with_capacity(n * m * 8);
        let mut columns = vec![vec![]; n];
        let mut density = vec![0.; n];
        for j in 0..n {
            for i in 0..m {
                costs.extend(w[i][j].to_ne_bytes());
                columns[j].push(w[i][j] as f64 / b[i] as f64)
            }
            density[j] = v[j] as f64 / columns[j].iter().sum::<f64>().max(1e-12);
        }
        let mut order = (0..n).collect::<Vec<_>>();
        order.sort_by(|&i, &j| density[j].total_cmp(&density[i]));
        let mut edges = vec![];
        for i in 0..n {
            for j in i + 1..n {
                let w = columns[i]
                    .iter()
                    .zip(&columns[j])
                    .fold(0., |a, (&x, &y)| x.mul_add(y, a));
                if w > 0. {
                    edges.push((i, j, w))
                }
            }
        }
        Ok(Self {
            values: v,
            capacity: b,
            weights: w,
            order,
            costs,
            edges,
        })
    }
    // The costs of one item in every resource.
    fn row(&self, item: usize) -> &[u8] {
        let size = 8 * self.capacity.len();
        &self.costs[size * item..][..size]
    }
    /// The value of a best packing if the search for it finishes in time.
    pub fn optimum(&self) -> Option<u64> {
        let mut x = vec![0; self.values.len()];
        prices::prove(self, &mut x).map(|_| dot(&x, self.values))
    }
    pub fn solve(&self, seed: u64, shots: usize) -> Result<Value> {
        let mut out = self.metrics(&self.sample(seed, shots, false))?;
        let mut answer: Vec<u8> = serde_json::from_value(out["answer"].take())?;
        out["proof"] = json!(prices::prove(self, &mut answer).map(|p| json!({"prices":p})));
        out["best"] = json!(dot(&answer, self.values));
        out["answer"] = json!(answer);
        Ok(out)
    }
    pub fn sample(&self, seed: u64, shots: usize, random: bool) -> Vec<u8> {
        let n = self.values.len();
        let bits = engine::proposals(n, &self.edges, seed, shots, random);
        (0..shots).flat_map(|k| row(&bits, n, k)).collect()
    }
    pub fn metrics(&self, raw: &[u8]) -> Result<Value> {
        let n = self.values.len();
        let mut y = vec![0; raw.len()];
        ensure!(
            repair(raw, &self.costs, self.capacity, &self.order, &mut y) && !raw.is_empty(),
            "repair failed"
        );
        let (mut raw_best, mut raw_valid, mut best, mut total, mut index) = (0, 0, 0, 0u64, 0);
        let mut seen = HashSet::new();
        for (i, (x, fixed)) in raw.chunks_exact(n).zip(y.chunks_exact(n)).enumerate() {
            seen.insert(x);
            if self
                .weights
                .iter()
                .zip(self.capacity)
                .all(|(w, &c)| dot(x, w) <= c)
            {
                raw_valid += 1;
                raw_best = raw_best.max(dot(x, self.values));
            }
            let score = dot(fixed, self.values);
            if score > best {
                best = score;
                index = i
            }
            total += score;
        }
        Ok(
            json!({"best":best,"raw_best":raw_best,"raw_valid":raw_valid,"unique":seen.len(),"mean":total as f64/(raw.len()/n) as f64,"answer":&y[index*n..(index+1)*n]}),
        )
    }
}
