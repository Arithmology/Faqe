#![forbid(unsafe_code)]

// One candidate per shot in the same 11 x 18 king lattice. Separate stages
// ensure that the sampler never receives the observations or exact solution.
#[allow(dead_code)]
#[path = "baseline.rs"]
pub(crate) mod engine;
#[allow(dead_code)]
#[path = "kernels/independent_set.rs"]
pub(crate) mod independent_set;

use independent_set::{repair, Mask};
use std::{io::Write, time::Instant};
fn bits(buf: &[u8]) -> Mask {
    std::array::from_fn(|i| u16::from_le_bytes([buf[i * 2], buf[i * 2 + 1]]))
}
fn count(a: Mask) -> u32 {
    a.iter().map(|u| u.count_ones()).sum()
}
fn valid(a: Mask, b: Mask) -> bool {
    let mut prev = 0;
    for (x, y) in a.into_iter().zip(b) {
        if y & !x != 0 || y & (prev | prev << 1 | prev >> 1 | y << 1) != 0 {
            return false;
        }
        prev = y;
    }
    true
}
fn adj(a: Mask) -> (Vec<(usize, usize)>, Vec<(usize, usize)>) {
    let mut sites = vec![];
    let mut edges = vec![];
    let mut ids = [[0; 11]; 18];
    for c in 0..18 {
        for r in 0..11 {
            if a[c] >> r & 1 == 0 {
                continue;
            }
            let i = sites.len();
            sites.push((c, r));
            ids[c][r] = i;
            if r > 0 && a[c] >> (r - 1) & 1 != 0 {
                edges.push((ids[c][r - 1], i));
            }
            if c > 0 {
                for h in r.saturating_sub(1)..=(r + 1).min(10) {
                    if a[c - 1] >> h & 1 != 0 {
                        edges.push((ids[c - 1][h], i));
                    }
                }
            }
        }
    }
    (sites, edges)
}
fn shot(a: Mask, seed: u64) -> Mask {
    let (sites, edges) = adj(a);
    let sample = engine::draw(sites.len(), &edges, seed);
    let mut ans = [0; 18];
    for (&(c, r), b) in sites.iter().zip(sample) {
        if b {
            ans[c] |= 1 << r;
        }
    }
    ans
}
// Exactly 233 independent 11-bit columns fit into four machine words.
// Bucket predecessors by score. The empty predecessor ensures that no
// transition can lose more than six (the largest independent column).
pub(crate) struct Patterns {
    feasible: Vec<Vec<(u8, u8)>>,
    compatible: Vec<[u64; 4]>,
}
pub(crate) fn patterns() -> Patterns {
    let masks: Vec<_> = (0..2048usize).filter(|s| s & (s << 1) == 0).collect();
    let mut compatible = vec![[0u64; 4]; masks.len()];
    let mut feasible = vec![vec![]; 2048];
    for (i, &s) in masks.iter().enumerate() {
        for (j, &t) in masks.iter().enumerate() {
            if s & (t | (t << 1) | (t >> 1)) == 0 {
                compatible[i][j / 64] |= 1 << (j % 64)
            }
        }
        for (col, set) in feasible.iter_mut().enumerate() {
            if s & !col == 0 {
                set.push((i as u8, s.count_ones() as u8))
            }
        }
    }
    Patterns {
        feasible,
        compatible,
    }
}
fn optimum(a: Mask, patterns: &Patterns) -> u8 {
    let mut scores = [[0u64; 4]; 7];
    scores[0][0] = 1;
    let mut best = 0u8;
    for col in a {
        let mut next = [[0u64; 4]; 7];
        let mut high = best;
        for &(i, cost) in &patterns.feasible[col as usize] {
            let [a, b, c, d] = patterns.compatible[i as usize];
            let mut s = best;
            loop {
                let [p, q, r, t] = scores[s as usize % 7];
                if (a & p) | (b & q) | (c & r) | (d & t) != 0 {
                    break;
                }
                s -= 1;
            }
            s += cost;
            // Lower scores are dominated by the empty current column.
            if s < best {
                continue;
            }
            high = high.max(s);
            next[s as usize % 7][i as usize / 64] |= 1 << (i % 64);
        }
        scores = next;
        best = high;
    }
    best
}
#[allow(dead_code)]
pub(crate) fn compare(
    data: &[u8],
    i: usize,
    patterns: &Patterns,
    mut record: impl FnMut(u32, u32, u32, u32),
) {
    for (j, p) in data.chunks_exact(72).enumerate() {
        let a = bits(p);
        if count(a) == 0 {
            continue;
        }
        let x = shot(a, 20261217 + (i as u64) * 1000000 + j as u64);
        record(
            optimum(a, patterns) as u32,
            count(repair(a, x)),
            count(repair(a, bits(&p[36..]))),
            count(repair(a, [0; 18])),
        );
    }
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("timed") {
        let mut totals = [0u64; 3];
        for i in 1..=45 {
            let data = std::fs::read(format!("compact/{i}.bin")).unwrap();
            for (j, p) in data.chunks_exact(72).enumerate() {
                let a = bits(p);
                if count(a) == 0 {
                    continue;
                }
                let x = shot(a, 20261217 + (i as u64) * 1000000 + j as u64);
                let y = repair(a, x);
                totals[0] += count(x) as u64;
                totals[1] += count(y) as u64;
                totals[2] += 1;
            }
        }
        println!("{:?}", totals);
        return;
    }

    let patterns = patterns();
    if std::env::args().nth(1).as_deref() == Some("optimal") {
        let start = Instant::now();
        let mut total = 0u64;
        let mut cases = 0u64;
        for i in 1..=45 {
            let data = std::fs::read(format!("compact/{i}.bin")).unwrap();
            for p in data.chunks_exact(72) {
                let a = bits(p);
                if count(a) > 0 {
                    total += optimum(a, &patterns) as u64;
                    cases += 1;
                }
            }
        }
        println!("{cases} {total} {}", start.elapsed().as_secs_f64());
        return;
    }
    let mut out = std::io::BufWriter::new(std::fs::File::create("results/mis.csv").unwrap());
    writeln!(out,"exp,index,n,opt,cpu_raw,hw_raw,cpu_valid,hw_valid,cpu_fixed,hw_fixed,greedy,draw_ns,repair_ns").unwrap();
    for i in 1..=45 {
        let data = std::fs::read(format!("compact/{i}.bin")).unwrap();
        assert_eq!(data.len() % 72, 0);
        for (j, p) in data.chunks_exact(72).enumerate() {
            let a = bits(p);
            if count(a) == 0 {
                continue;
            }
            let t = Instant::now();
            let x = shot(a, 20261217 + (i as u64) * 1000000 + j as u64);
            let raw = t.elapsed().as_nanos();
            let y = repair(a, x);
            let ns = t.elapsed().as_nanos();
            let b = bits(&p[36..]);
            let z = repair(a, b);
            let greedy = repair(a, [0; 18]);
            let opt = optimum(a, &patterns) as u32;
            assert!(opt > 0 && count(y).max(count(z)).max(count(greedy)) <= opt);
            writeln!(
                out,
                "{i},{j},{},{},{},{},{},{},{},{},{},{},{}",
                count(a),
                opt,
                count(x),
                count(b),
                valid(a, x) as u8,
                valid(a, b) as u8,
                count(y),
                count(z),
                count(greedy),
                raw,
                ns - raw
            )
            .unwrap();
        }
    }
}

#[test]
fn compare_column_dp() {
    let packed = patterns();
    fn scalar(a: Mask, patterns: &[Vec<(usize, usize, u8)>]) -> u8 {
        let mut dp = [0u8; 2048];
        let mut prev = 0;
        for col in a {
            let p = &patterns[prev];
            let mut next = [0u8; 2048];
            for &(s, _, cost) in &patterns[col as usize] {
                let mut best = 0;
                for &(t, block, _) in p {
                    if s & block == 0 {
                        best = best.max(dp[t]);
                    }
                }
                next[s] = best + cost;
            }
            dp = next;
            prev = col as usize;
        }
        patterns[prev].iter().map(|&(s, _, _)| dp[s]).max().unwrap()
    }
    let patterns: Vec<Vec<_>> = (0..2048usize)
        .map(|avail| {
            (0..2048usize)
                .filter(|&s| s & !avail == 0 && s & (s << 1) == 0)
                .map(|s| (s, s | s << 1 | s >> 1, s.count_ones() as u8))
                .collect()
        })
        .collect();

    let mut x = 741u64;
    for _ in 0..256 {
        let board = std::array::from_fn(|_| {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
            (x >> 53) as u16
        });
        assert_eq!(optimum(board, &packed), scalar(board, &patterns));
    }
    assert_eq!(optimum([2047; 18], &packed), 54)
}
