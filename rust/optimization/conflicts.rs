//! Larger independent sets by weighing conflicts where the exact search is out of reach. See
//! docs/algorithms/independent_set.md.
use crate::lattice::engine::Rng;
use crate::lattice::independent_set::{Link, Tally};
use std::cmp::Reverse;

// The work of a search: vertices read and neighbors updated.
const WORK: u64 = 1 << 29;
// A key holds the weight of a vertex's edges into the set above the step of its last move.
const STEPS: u64 = 1 << 24;

// The vertex with the lowest key, apart from `skip`. None if every vertex is in the set.
fn lowest(keys: &mut [u64], skip: Option<usize>) -> Option<usize> {
    let held = skip.map(|v| std::mem::replace(&mut keys[v], u64::MAX));
    let (mut low, mut at) = (u64::MAX, None);
    for (v, &key) in keys.iter().enumerate() {
        if key < low {
            low = key;
            at = Some(v);
        }
    }
    if let (Some(v), Some(key)) = (skip, held) {
        keys[v] = key;
    }
    at
}

/// Replace the answer, an independent set, by a larger one if the search finds it. `near`
/// lists the neighbors of each vertex in order, each once.
pub(super) fn search(near: &[Vec<usize>], seed: u64, answer: &mut [u8]) {
    search_for(near, seed, WORK, answer);
}

fn search_for(near: &[Vec<usize>], seed: u64, work: u64, answer: &mut [u8]) {
    let n = near.len();
    // Number the edges, and list the neighbors of each vertex with the edges to them.
    let mut ends = Vec::with_capacity(near.iter().map(Vec::len).sum::<usize>() / 2);
    let mut links: Vec<Vec<Link>> = near
        .iter()
        .map(|row| Vec::with_capacity(row.len()))
        .collect();
    for (v, row) in near.iter().enumerate() {
        for &u in row.iter().filter(|&&u| u > v) {
            let e = ends.len() as u32;
            links[v].push((u as u32, e));
            links[u].push((v as u32, e));
            ends.push((v as u32, u as u32));
        }
    }
    let mut weights = vec![1; ends.len()];
    let mut inside = answer.to_vec();
    let mut score: Vec<u64> = links
        .iter()
        .map(|row| row.iter().filter(|l| inside[l.0 as usize] == 1).count() as u64)
        .collect();
    // Outside the set, the vertex with the lowest key joins next. Inside it, keys are the largest.
    let mut keys: Vec<u64> = (0..n)
        .map(|v| match inside[v] {
            1 => u64::MAX,
            _ => score[v] * STEPS,
        })
        .collect();
    // The step of each vertex's last move, and whether a neighbor has moved since it last joined.
    let mut moved = vec![0; n];
    let mut changed = vec![true; n];
    let (mut list, mut place) = (vec![0; ends.len()], vec![0; ends.len()]);
    let mut tally = Tally {
        inside: &mut inside,
        score: &mut score,
        list: &mut list,
        place: &mut place,
        count: 0,
    };
    let mut size = answer.iter().filter(|&&x| x == 1).count();
    let (start, mut most) = (size, size);
    let mut best = answer.to_vec();
    let mut rng = Rng(!seed);
    let (mut spent, mut held) = (0, None);
    for step in 1..STEPS {
        // Without edges in the set, keep it and add a vertex. With some, exchange two.
        let exchange = tally.count > 0;
        if !exchange && size > most {
            most = size;
            best.copy_from_slice(tally.inside);
        }
        if spent >= work {
            break;
        }
        // Among equal keys, the vertex that has waited longest goes first. The vertex that
        // left in the last exchange may not return at once.
        let Some(u) = lowest(&mut keys, held.filter(|_| exchange)) else {
            break;
        };
        moved[u] = step;
        tally.toggle(u, &links[u], &weights, |x, s, joined| {
            changed[x] = true;
            if !joined {
                keys[x] = s * STEPS + moved[x];
            }
        });
        keys[u] = u64::MAX;
        changed[u] = false;
        size += 1;
        spent += (n + links[u].len()) as u64;
        if !exchange {
            continue;
        }
        // One end of a random edge in the set leaves. It must have a neighbor that moved since
        // it joined, if one end has. Then the heavier edges, then the one that waited longest.
        let e = tally.list[((rng.next() as u128 * tally.count as u128) >> 64) as usize] as usize;
        let (a, b) = (ends[e].0 as usize, ends[e].1 as usize);
        let rank = |v: usize| (changed[v], tally.score[v], Reverse(moved[v]));
        let v = if rank(a) >= rank(b) { a } else { b };
        moved[v] = step;
        tally.toggle(v, &links[v], &weights, |x, s, joined| {
            changed[x] = true;
            if !joined {
                keys[x] = s * STEPS + moved[x];
            }
        });
        keys[v] = tally.score[v] * STEPS + step;
        size -= 1;
        held = Some(v);
        // Edges that stay in the set weigh more each step.
        tally.heavier(&ends, &mut weights);
        spent += (links[v].len() + tally.count) as u64;
    }
    if tally.count == 0 && size > most {
        most = size;
        best.copy_from_slice(tally.inside);
    }
    let independent = ends
        .iter()
        .all(|&(a, b)| best[a as usize] + best[b as usize] < 2);
    if most > start && independent {
        answer.copy_from_slice(&best);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(mut state: u64) -> impl FnMut(usize) -> usize {
        move |k| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            (state >> 33) as usize % k
        }
    }

    // Each pair of vertices is joined with a chance of `percent` in a hundred.
    fn graph(n: usize, percent: usize, draw: &mut impl FnMut(usize) -> usize) -> Vec<Vec<usize>> {
        let mut near = vec![vec![]; n];
        for v in 0..n {
            for u in 0..v {
                if draw(100) < percent {
                    near[u].push(v);
                    near[v].push(u);
                }
            }
        }
        near.iter_mut().for_each(|row| row.sort_unstable());
        near
    }

    fn independent(near: &[Vec<usize>], x: &[u8]) -> bool {
        (0..near.len()).all(|v| x[v] == 0 || near[v].iter().all(|&u| x[u] == 0))
    }

    // The exact search knows the largest sets of these graphs. From one vertex, the weighted
    // search must reach them.
    #[test]
    fn proven_sets() {
        let mut draw = numbers(5150);
        for case in 0..80 {
            let n = 40 + case;
            let near = graph(n, [6, 12, 25, 50, 80][case % 5], &mut draw);
            let mut best = vec![0; n];
            assert!(super::super::cliques::prove(&near, &mut best).is_some());
            let mut found = vec![0; n];
            found[case % n] = 1;
            search_for(&near, case as u64, 1 << 22, &mut found);
            assert!(independent(&near, &found), "case {case}");
            let size = |x: &[u8]| x.iter().filter(|&&b| b == 1).count();
            assert_eq!(size(&found), size(&best), "case {case}");
        }
    }

    // An answer that is already a largest set stays as it is.
    #[test]
    fn best_stays() {
        let mut draw = numbers(77);
        for case in 0..20 {
            let n = 30 + case;
            let near = graph(n, 20, &mut draw);
            let mut best = vec![0; n];
            super::super::cliques::prove(&near, &mut best).unwrap();
            let mut found = best.clone();
            search_for(&near, case as u64, 1 << 18, &mut found);
            assert_eq!(found, best, "case {case}");
        }
    }

    // Another seed gives another set here, and so would a machine that counts differently.
    #[test]
    fn same_everywhere() {
        let mut draw = numbers(8227);
        let near = graph(400, 10, &mut draw);
        let sets = [1, 2, 3].map(|seed| {
            let mut found = vec![0; 400];
            search_for(&near, seed, 1 << 23, &mut found);
            assert!(independent(&near, &found));
            let members = (0..400).filter(|&v| found[v] == 1);
            (members.clone().count(), members.sum::<usize>())
        });
        assert_eq!(sets, [(51, 11074), (51, 11257), (51, 10800)]);
    }
}
