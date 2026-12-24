//! Largest independent sets of dense graphs by branch and bound, with the search order as
//! proof. See docs/algorithms/independent_set.md.
use crate::lattice::independent_set::clique;
use std::cmp::Reverse;
use std::collections::VecDeque;

// Words of the neighbor matrix read by the exact search, which bounds its time. Every row
// counts as at least four.
const WORDS: usize = 1 << 27;
// Moves of the local search, and how many a dropped vertex sits out.
const MOVES: u64 = 1 << 16;
const PAUSE: u64 = 10;

// Pick the vertex with the fewest picked neighbors, drop those neighbors and repeat. Among
// equals, the vertex that moved least recently goes first. Keeps the largest set seen.
fn improve(near: &[Vec<usize>], best: &mut [u8]) {
    // The smallest key goes first. From the top it holds whether the vertex is picked, whether
    // it sits out, its picked neighbors and its last move.
    const PICKED: u64 = 1 << 63;
    const PAUSED: u64 = 1 << 62;
    const CLASH: u64 = 1 << 32;
    let mut keys: Vec<_> = best.iter().map(|&b| u64::from(b) * PICKED).collect();
    for (row, _) in near.iter().zip(best.iter()).filter(|(_, &b)| b == 1) {
        row.iter().for_each(|&u| keys[u] += CLASH);
    }
    let mut size = best.iter().filter(|&&b| b == 1).count();
    let mut most = size;
    let mut paused: VecDeque<(u64, usize)> = VecDeque::new();
    for step in 1..=MOVES {
        while let Some((_, u)) = paused.pop_front_if(|p| p.0 <= step) {
            keys[u] -= PAUSED;
        }
        let low = keys.iter().copied().min().unwrap_or(PAUSED);
        if low >= PAUSED {
            continue;
        }
        let v = keys.iter().position(|&k| k == low).unwrap();
        for &u in &near[v] {
            keys[u] += CLASH;
            if keys[u] >= PICKED {
                keys[u] = PAUSED | CLASH | step;
                paused.push_back((step + PAUSE, u));
                near[u].iter().for_each(|&w| keys[w] -= CLASH);
                size -= 1;
            }
        }
        keys[v] = PICKED | step;
        size += 1;
        if size > most {
            most = size;
            for (b, &k) in best.iter_mut().zip(&keys) {
                *b = u8::from(k >= PICKED);
            }
        }
    }
}

// Vertices with many neighbors come last. The search branches on the last ones first, and
// they rule out the most.
fn arrange(near: &[Vec<usize>]) -> Vec<usize> {
    let mut degree: Vec<_> = near.iter().map(Vec::len).collect();
    let mut left: Vec<_> = (0..near.len()).collect();
    let mut order = Vec::with_capacity(near.len());
    while let Some(i) = (0..left.len()).max_by_key(|&i| (degree[left[i]], Reverse(left[i]))) {
        let v = left.swap_remove(i);
        near[v].iter().for_each(|&u| degree[u] -= 1);
        order.push(v);
    }
    order.reverse();
    order
}

fn bits(places: impl Iterator<Item = usize>, n: usize) -> Vec<u64> {
    let mut row = vec![0; n.div_ceil(64)];
    places.for_each(|i| row[i / 64] |= 1 << (i % 64));
    row
}

struct Search {
    // One row of bits per vertex, for its neighbors.
    near: Vec<Vec<u64>>,
    picked: Vec<usize>,
    best: Vec<usize>,
    words: usize,
}
impl Search {
    // Look for a larger set that adds free vertices to the picked ones. No free vertex has a
    // picked neighbor. False if the search takes too long.
    fn visit(&mut self, mut free: Vec<u64>) -> bool {
        // An independent set has at most one vertex in each clique. Take out as many cliques
        // as the best set has vertices beyond the picked ones. A larger set then needs one of
        // the vertices that are left.
        let mut rest = free.clone();
        let mut common = vec![0; free.len()];
        let mut rows = 1;
        for _ in self.picked.len()..self.best.len() {
            let near = &self.near;
            rows += clique(&mut rest, &mut common, |v| &near[v]);
        }
        self.words += rows * free.len().max(4);
        if self.words > WORDS {
            return false;
        }
        while let Some(i) = rest.iter().rposition(|&word| word != 0) {
            let bit = 1 << rest[i].ilog2();
            let v = 64 * i + rest[i].ilog2() as usize;
            rest[i] ^= bit;
            free[i] ^= bit;
            self.picked.push(v);
            if self.picked.len() > self.best.len() {
                self.best.clone_from(&self.picked);
            }
            let next = free.iter().zip(&self.near[v]).map(|(f, n)| f & !n);
            let settled = self.visit(next.collect());
            self.picked.pop();
            if !settled {
                return false;
            }
        }
        true
    }
}

// The order of an exact search that finds no set larger than the answer. A larger set replaces
// the answer first. None if the search takes too long.
pub(super) fn prove(near: &[Vec<usize>], answer: &mut [u8]) -> Option<Vec<usize>> {
    let n = near.len();
    let order = arrange(near);
    let mut turn = vec![0; n];
    for (i, &v) in order.iter().enumerate() {
        turn[v] = i;
    }
    let start: Vec<_> = (0..n).filter(|&i| answer[order[i]] == 1).collect();
    let mut search = Search {
        near: order
            .iter()
            .map(|&v| bits(near[v].iter().map(|&u| turn[u]), n))
            .collect(),
        picked: vec![],
        best: start.clone(),
        words: 0,
    };
    let settled = search.visit(bits(0..n, n));
    if search.best.len() > start.len() {
        answer.fill(0);
        search.best.iter().for_each(|&i| answer[order[i]] = 1);
    }
    settled.then_some(order)
}

/// The search order that proves the answer is a largest independent set. The local and the
/// exact search replace the answer by any larger set they find. None if the exact one takes
/// too long, and then the weighted search tries for a larger set. The answer must be
/// independent, and afterwards no vertex can join it.
pub(super) fn set(mut near: Vec<Vec<usize>>, seed: u64, answer: &mut [u8]) -> Option<Vec<usize>> {
    for row in &mut near {
        row.sort_unstable();
        row.dedup();
    }
    improve(&near, answer);
    let order = prove(&near, answer);
    if order.is_none() {
        super::conflicts::search(&near, seed, answer);
    }
    // A search that stops early may leave out a vertex that still fits.
    for (v, row) in near.iter().enumerate() {
        if answer[v] == 0 && row.iter().all(|&u| answer[u] == 0) {
            answer[v] = 1;
        }
    }
    order
}

// The local search usually finds a largest set, so start the exact one from poor answers.
#[test]
fn exact_search_alone() {
    let mut state = 90210u64;
    let mut draw = |k: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (state >> 33) % k
    };
    for case in 0..300 {
        let n = 1 + draw(12) as usize;
        let mut near = vec![vec![]; n];
        for (u, v) in (0..n).flat_map(|u| (0..u).map(move |v| (u, v))) {
            if draw(10) < case % 11 {
                near[u].push(v);
                near[v].push(u);
            }
        }
        let independent = |s: usize| {
            let near = |v: usize| near[v].iter().map(|u| 1 << u).sum::<usize>();
            (0..n).all(|v| s >> v & 1 == 0 || s & near(v) == 0)
        };
        let sets: Vec<_> = (0..1usize << n).filter(|&s| independent(s)).collect();
        let largest = sets.iter().map(|s| s.count_ones()).max().unwrap();
        for start in [0, sets[draw(sets.len() as u64) as usize]] {
            let mut answer: Vec<_> = (0..n).map(|v| (start >> v & 1) as u8).collect();
            assert!(prove(&near, &mut answer).is_some());
            let found = (0..n).map(|v| usize::from(answer[v]) << v).sum::<usize>();
            assert!(independent(found) && found.count_ones() == largest);
            // An answer that is already a largest set stays.
            assert!(start.count_ones() < largest || found == start);
        }
    }
}
