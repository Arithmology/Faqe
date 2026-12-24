#![forbid(unsafe_code)]

#[path = "kernels/maxcut.rs"]
pub(crate) mod maxcut;

// One 64-bit word per vertex. Bit k is the spin in candidate k.
use std::io::{self, Read, Write};
use std::time::Instant;

pub(crate) struct Rng(pub(crate) u64);
impl Rng {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        x ^ (x >> 31)
    }
    fn shuffle(&mut self, a: &mut [usize]) {
        for i in (1..a.len()).rev() {
            let j = ((self.next() as u128 * (i + 1) as u128) >> 64) as usize;
            a.swap(i, j);
        }
    }
}
#[derive(Clone, Copy)]
struct Edge {
    u: usize,
    v: usize,
    w: f64,
}
fn mask(w: f64) -> u64 {
    if w > 0.0 {
        u64::MAX
    } else {
        0
    }
}

fn root(par: &mut [usize], mut a: usize) -> usize {
    while par[a] != a {
        par[a] = par[par[a]];
        a = par[a];
    }
    a
}
// Parent-first traversal. noise is the number of fair masks to AND, or zero for no noise.
#[derive(Clone, Copy, Debug)]
struct Gate {
    v: usize,
    p: usize,
    parity: u64,
    noise: u8,
}

fn compile(n: usize, edges: &[Edge], order: &[usize], control: bool) -> Vec<Gate> {
    let mut par: Vec<_> = (0..n).collect();
    let mut tree = vec![Vec::new(); n];
    let mut chords = Vec::new();
    for &i in order {
        let Edge { u, v, w } = edges[i];
        let (a, b) = (root(&mut par, u), root(&mut par, v));
        if a != b {
            par[a] = b;
            tree[u].push((v, w));
            tree[v].push((u, w));
        } else {
            chords.push(i);
        }
    }
    let mut gates = Vec::with_capacity(n);
    let mut depth = vec![0usize; n];
    let mut sign = vec![0u64; n];
    let mut weight = vec![0.; n];
    par.fill(usize::MAX);
    for r in 0..n {
        if par[r] != usize::MAX {
            continue;
        }
        par[r] = r;
        let mut k = gates.len();
        gates.push(Gate {
            v: r,
            p: r,
            parity: 0,
            noise: 0,
        });
        while k < gates.len() {
            let u = gates[k].v;
            k += 1;
            for &(v, w) in &tree[u] {
                if par[v] != usize::MAX {
                    continue;
                }
                par[v] = u;
                depth[v] = depth[u] + 1;
                sign[v] = sign[u] ^ mask(w);
                weight[v] = w.abs();
                gates.push(Gate {
                    v,
                    p: u,
                    parity: mask(w),
                    noise: 0,
                });
            }
        }
    }
    if control {
        return gates;
    }
    // Count each chord exactly on the tree path joining its endpoints.
    // Flipping a tree parity toggles precisely these crossing chords.
    let mut lose = vec![0.; n];
    let mut gain = vec![0.; n];
    for i in chords {
        let Edge { mut u, mut v, w } = edges[i];
        let costs = if sign[u] ^ sign[v] == mask(w) {
            &mut lose
        } else {
            &mut gain
        };
        while u != v {
            if depth[u] < depth[v] {
                std::mem::swap(&mut u, &mut v);
            }
            costs[u] += w.abs();
            u = par[u];
        }
    }
    for g in &mut gates {
        let v = g.v;
        let (b, c) = (gain[v], weight[v] + lose[v]);
        g.noise = if b == 0. || weight[v] > b + lose[v] {
            0
        } else if b > c {
            2
        } else if b == c {
            4
        } else if b * 2. >= c {
            6
        } else {
            0
        };
    }
    gates
}
fn sample(gates: &[Gate], x: &mut [u64], rng: &mut Rng) {
    for &Gate {
        v,
        p,
        parity,
        noise,
    } in gates
    {
        if v == p {
            x[v] = rng.next();
            continue;
        }
        let mut error = 0;
        if noise != 0 {
            error = rng.next();
            for _ in 1..noise {
                error &= rng.next();
            }
        }
        x[v] = x[p] ^ parity ^ error;
    }
}
// Compile strict single-vertex improvements into Boolean functions for degree <= 3.
// High degree uses the identical ordered floating-point sum in every lane.
struct Rule {
    near: Vec<(usize, f64)>,
    winners: u8,
    slack: f64,
}
fn rules(n: usize, edges: &[Edge]) -> Vec<Rule> {
    let mut rows: Vec<Rule> = (0..n)
        .map(|_| Rule {
            near: vec![],
            winners: 0,
            slack: 0.,
        })
        .collect();
    for &Edge { u, v, w } in edges {
        rows[u].near.push((v, w));
        rows[v].near.push((u, w));
    }
    for r in &mut rows {
        // A sum of d terms rounds by less than d * 2^-53 of their total size. Gains above
        // this slack are therefore real up to degree 9000, and each flip raises the cut.
        r.slack = 1e-12 * r.near.iter().map(|(_, w)| w.abs()).sum::<f64>();
        if r.near.len() > 3 {
            continue;
        }
        for s in 1u8..(1 << r.near.len()) {
            let g: f64 = r
                .near
                .iter()
                .enumerate()
                .map(|(i, (_, w))| if (s >> i) & 1 == 1 { w.abs() } else { -w.abs() })
                .sum();
            if g > r.slack && !(1..s).any(|a| a & s == a && r.winners & (1 << a) != 0) {
                r.winners |= 1 << s;
            }
        }
    }
    rows
}
// Decide eight lanes of a high-degree vertex together.
fn wins(x: &[u64], u: usize, r: &Rule, lane: usize) -> u64 {
    let mut gain = [0.; 8];
    for &(v, w) in &r.near {
        let cut = (x[u] ^ x[v]) >> lane;
        for (k, g) in gain.iter_mut().enumerate() {
            *g += if (cut >> k) & 1 == 0 { w } else { -w };
        }
    }
    let mut flip = 0;
    for (k, &g) in gain.iter().enumerate() {
        flip |= ((g > r.slack) as u64) << (lane + k);
    }
    flip
}
// Random graphs settle within a few dozen passes. A defect that moves one vertex per
// pass can need thousands. Stopping early still leaves a valid cut in every lane.
const PASSES: usize = 100;
fn improve(x: &mut [u64], rows: &[Rule], active: u64) {
    // A vertex that stayed put or has just flipped gains nothing until a neighbor flips.
    // Look at it again only in the lanes where that has happened.
    let mut stale = vec![active; rows.len()];
    for _ in 0..PASSES {
        let mut changed = 0;
        for (u, r) in rows.iter().enumerate() {
            let look = std::mem::take(&mut stale[u]);
            if look == 0 {
                continue;
            }
            let mut flip = 0;
            if r.near.len() <= 3 {
                let mut bad = [0; 3];
                for (j, &(v, w)) in r.near.iter().enumerate() {
                    bad[j] = x[u] ^ x[v] ^ mask(w);
                }
                flip = maxcut::winning_lanes(bad, r.winners, look);
            } else {
                for lane in (0..64).step_by(8) {
                    if (look >> lane) & 255 != 0 {
                        flip |= wins(x, u, r, lane) & look;
                    }
                }
            }
            if flip != 0 {
                x[u] ^= flip;
                for &(v, _) in &r.near {
                    stale[v] |= flip;
                }
                changed |= flip;
            }
        }
        if changed == 0 {
            return;
        }
    }
}
struct ResultSet {
    bits: Vec<u64>,
    best: f64,
    idx: usize,
}
fn score(x: &[u64], edges: &[Edge], active: u64, start: usize) -> (f64, usize) {
    let (mut best, mut idx) = (f64::NEG_INFINITY, start);
    let mut values = [0.; 64];
    let mut total = 0.;
    for &Edge { u, v, w } in edges {
        if w > 0. {
            total += w;
        }
        let mut bad = (x[u] ^ x[v] ^ mask(w)) & active;
        while bad != 0 {
            values[bad.trailing_zeros() as usize] -= w.abs();
            bad &= bad - 1;
        }
    }
    for (k, v) in values[..active.count_ones() as usize].iter().enumerate() {
        if total + v > best {
            best = total + v;
            idx = start + k;
        }
    }
    (best, idx)
}
fn check(n: usize, edges: &[Edge], out: &ResultSet) {
    let x = &out.bits[out.idx / 64 * n..];
    let cut: f64 = edges
        .iter()
        .filter(|e| ((x[e.u] ^ x[e.v]) >> (out.idx % 64)) & 1 != 0)
        .map(|e| e.w)
        .sum();
    assert!((cut - out.best).abs() < 1e-8);
}
fn fill(
    n: usize,
    edges: &[Edge],
    mut rng: &mut Rng,
    budget: usize,
    method: &str,
    bits: &mut [u64],
) {
    let batches = (budget + 63) / 64;
    let mut order = vec![];
    let mut ties = vec![];
    if method != "random" {
        order.extend(0..edges.len());
        order.sort_by(|&a, &b| edges[b].w.abs().total_cmp(&edges[a].w.abs()));
        let mut i = 0;
        while i < order.len() {
            let mut j = i + 1;
            while j < order.len() && edges[order[i]].w.abs() == edges[order[j]].w.abs() {
                j += 1;
            }
            if j > i + 1 {
                ties.push(i..j);
            }
            i = j;
        }
    }
    let mut gates = vec![];
    for b in 0..batches {
        let x = &mut bits[b * n..(b + 1) * n];
        if method == "random" {
            x.iter_mut().for_each(|u| *u = rng.next());
        } else if method == "tree" && !ties.is_empty() {
            // Classical control uses a fresh tie-break for every candidate.
            let mut spin = vec![0u64; n];
            for k in 0..(budget - 64 * b).min(64) {
                for range in &ties {
                    rng.shuffle(&mut order[range.clone()]);
                }
                let tree = compile(n, edges, &order, true);
                for g in tree {
                    spin[g.v] = if g.v == g.p {
                        rng.next() & 1
                    } else {
                        spin[g.p] ^ (g.parity & 1)
                    };
                    x[g.v] |= spin[g.v] << k;
                }
            }
        } else {
            if b == 0 || !ties.is_empty() {
                for range in &ties {
                    rng.shuffle(&mut order[range.clone()]);
                }
                gates = compile(n, edges, &order, method == "tree");
            }
            sample(&gates, x, &mut rng);
        }
    }
}
#[allow(dead_code)]
pub(crate) fn proposals(
    n: usize,
    edges: &[(usize, usize, f64)],
    seed: u64,
    shots: usize,
    random: bool,
) -> Vec<u64> {
    let graph: Vec<_> = edges.iter().map(|&(u, v, w)| Edge { u, v, w }).collect();
    let mut bits = vec![0; n * ((shots + 63) / 64)];
    fill(
        n,
        &graph,
        &mut Rng(seed),
        shots,
        if random { "random" } else { "parity" },
        &mut bits,
    );
    bits
}
fn solve(
    n: usize,
    edges: &[Edge],
    seed: u64,
    budget: usize,
    method: &str,
    search: bool,
) -> (ResultSet, u128, Option<(ResultSet, u128)>) {
    let start = Instant::now();
    let mut rng = Rng(seed);
    let batches = (budget + 63) / 64;
    let empty = || ResultSet {
        bits: vec![0; n * batches],
        best: f64::NEG_INFINITY,
        idx: 0,
    };
    let mut raw = empty();
    fill(n, edges, &mut rng, budget, method, &mut raw.bits);
    for b in 0..batches {
        let active = maxcut::active(budget - 64 * b);
        let x = &raw.bits[n * b..n * (b + 1)];
        let (best, idx) = score(x, edges, active, b * 64);
        if best > raw.best {
            raw.best = best;
            raw.idx = idx;
        }
    }
    check(n, edges, &raw);
    let t = start.elapsed().as_nanos();
    let post = search.then(|| {
        let rules = rules(n, edges);
        let mut y = empty();
        for b in 0..batches {
            let active = maxcut::active(budget - 64 * b);
            let x = &mut y.bits[n * b..n * (b + 1)];
            x.copy_from_slice(&raw.bits[n * b..n * (b + 1)]);
            improve(x, &rules, active);
            let (best, idx) = score(x, edges, active, b * 64);
            if best > y.best {
                y.best = best;
                y.idx = idx;
            }
        }
        check(n, edges, &y);
        (y, start.elapsed().as_nanos())
    });
    (raw, t, post)
}
// Improve every sampled candidate until no single flip helps or the passes run out.
#[allow(dead_code)]
pub(crate) fn refine(n: usize, edges: &[(usize, usize, f64)], shots: usize, bits: &mut [u64]) {
    let graph: Vec<_> = edges.iter().map(|&(u, v, w)| Edge { u, v, w }).collect();
    let rows = rules(n, &graph);
    for (b, x) in bits.chunks_exact_mut(n).enumerate() {
        improve(x, &rows, maxcut::active(shots - 64 * b));
    }
}
// The lattice archive uses one raw candidate from the same sampler.
#[allow(dead_code)]
pub(crate) fn draw(n: usize, edges: &[(usize, usize)], seed: u64) -> Vec<bool> {
    let e: Vec<_> = edges.iter().map(|&(u, v)| Edge { u, v, w: 1. }).collect();
    let mut raw = vec![0; n];
    fill(n, &e, &mut Rng(seed), 1, "parity", &mut raw);
    raw.iter().map(|b| b & 1 != 0).collect()
}
// Input contains the graph only, followed by method/seed/budget/refine commands.
// Emit timing and best score, then the packed candidate matrix in little-endian order.
fn main() {
    let mut text = String::new();
    io::stdin().read_to_string(&mut text).unwrap();
    let mut a = text.split_whitespace();
    let n: usize = a.next().unwrap().parse().unwrap();
    let m: usize = a.next().unwrap().parse().unwrap();
    let edges: Vec<Edge> = (0..m)
        .map(|_| Edge {
            u: a.next().unwrap().parse().unwrap(),
            v: a.next().unwrap().parse().unwrap(),
            w: a.next().unwrap().parse().unwrap(),
        })
        .collect();
    assert!(
        n > 0
            && edges
                .iter()
                .all(|e| e.u < n && e.v < n && e.u != e.v && e.w.is_finite())
    );
    let mut out = io::BufWriter::new(io::stdout().lock());
    while let Some(method) = a.next() {
        assert!(matches!(method, "tree" | "parity" | "random"));
        let seed = a.next().unwrap().parse().unwrap();
        let k: usize = a.next().unwrap().parse().unwrap();
        assert!(k > 0 && k <= 4096);
        let search = a.next().unwrap() == "1";
        let (raw, t, post) = solve(n, &edges, seed, k, method, search);
        let mut emit = |v: ResultSet, ns: u128| {
            writeln!(out, "{ns} {} {}", v.best, v.idx).unwrap();
            for word in v.bits {
                out.write_all(&word.to_le_bytes()).unwrap();
            }
        };
        emit(raw, t);
        if let Some((y, ns)) = post {
            emit(y, ns);
        }
    }
}
#[test]
fn compare_scalar_search() {
    // One candidate at a time, every vertex in every pass, straight from the definition.
    fn settle(n: usize, edges: &[Edge], x: &mut [bool]) {
        let mut moved = true;
        while moved {
            moved = false;
            for u in 0..n {
                let (mut gain, mut size) = (0., 0.);
                for e in edges.iter().filter(|e| e.u == u || e.v == u) {
                    gain += if x[e.u] == x[e.v] { e.w } else { -e.w };
                    size += e.w.abs();
                }
                if gain > 1e-12 * size {
                    x[u] = !x[u];
                    moved = true;
                }
            }
        }
    }
    let mut rng = Rng(8227);
    for case in 0..120 {
        // Degrees on both sides of the three-edge limit, with full and partial batches.
        let n = 2 + case % 23;
        let mut edges = vec![];
        for u in 0..n {
            for v in 0..u {
                if rng.next() % n as u64 <= case as u64 % 9 {
                    let w = (rng.next() >> 11) as f64 / (1u64 << 52) as f64 - 1.;
                    let w = if case % 2 == 0 { w } else { (3. * w).round() };
                    edges.push(Edge { u, v, w });
                }
            }
        }
        let start: Vec<_> = (0..n).map(|_| rng.next()).collect();
        for shots in [1, 37, 64] {
            let mut packed = start.clone();
            improve(&mut packed, &rules(n, &edges), maxcut::active(shots));
            for k in 0..64 {
                let lane = |x: &[u64]| x.iter().map(|v| (v >> k) & 1 != 0).collect::<Vec<_>>();
                let mut expected = lane(&start);
                if k < shots {
                    settle(n, &edges, &mut expected);
                }
                assert_eq!(lane(&packed), expected, "case {case}, lane {k} of {shots}");
            }
        }
    }
}
