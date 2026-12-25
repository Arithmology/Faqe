#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/faqe/native/kernels/independent_set.rs"]
mod kernel;
use kernel::{clique, repair, Link, Mask, Tally};

// Characterize the result directly. Independence plus an earlier accepted
// neighbor for every rejection uniquely determines the ordered greedy set.
fn check(available: Mask, proposal: Mask, out: Mask) {
    let mut previous = 0u16;
    let mut previous_first = 0u16;
    for c in 0..18 {
        let y = out[c];
        let first = y & proposal[c];
        let sites = available[c] & 0x7ff;
        let rejected = sites & !y;
        let left = previous | previous << 1 | previous >> 1;
        assert!(y & !sites == 0);
        assert!(y & (left | y << 1) == 0);

        // A rejected proposal needs a prior proposal to its left or below.
        let prior = previous_first | previous_first << 1 | previous_first >> 1 | first << 1;
        assert!(rejected & proposal[c] & !prior == 0);

        // In the second pass all selected proposals already count, including
        // those above or to the right. Every rejected site is thus covered.
        let right_first = if c < 17 {
            out[c + 1] & proposal[c + 1]
        } else {
            0
        };
        let earlier =
            left | y << 1 | first >> 1 | right_first | right_first << 1 | right_first >> 1;
        assert!(rejected & !earlier == 0);
        previous = y;
        previous_first = first;
    }
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(20)]
fn ordered_maximal_set() {
    let available = kani::any();
    let proposal = kani::any();
    check(available, proposal, repair(available, proposal));
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(12)]
fn ordered_column() {
    let input: u16 = kani::any();
    let mut expected = 0;
    for row in 0..11 {
        let bit = 1 << row;
        if input & bit != 0 && expected & (bit >> 1) == 0 {
            expected |= bit;
        }
    }
    assert!(kernel::select(input) == expected);
}

// Independent coordinate implementation. Visit sites in priority order, then
// check the distance to every accepted site, without packed neighborhoods.
#[cfg(test)]
fn reference(available: Mask, proposal: Mask) -> Mask {
    let mut selected = [(0usize, 0usize); 198];
    let mut n = 0;
    let mut expected = [0; 18];
    for take in [true, false] {
        for c in 0..18 {
            if available[c] == 0 {
                continue;
            }
            for r in 0..11 {
                let bit = 1 << r;
                if available[c] & bit != 0
                    && (proposal[c] & bit != 0) == take
                    && selected[..n]
                        .iter()
                        .all(|&(i, j)| i.abs_diff(c) > 1 || j.abs_diff(r) > 1)
                {
                    selected[n] = (c, r);
                    n += 1;
                    expected[c] |= bit;
                }
            }
        }
    }
    expected
}

#[test]
fn oracle() {
    for (col, row) in [(0, 0), (7, 4), (15, 8)] {
        let board = |v: u16| {
            let mut b = [0; 18];
            for i in 0..3 {
                b[col + i] = ((v >> (3 * i)) & 7) << row;
            }
            b
        };
        for a in 0..512 {
            for p in 0..512 {
                let (available, proposal) = (board(a), board(p));
                let out = repair(available, proposal);
                check(available, proposal, out);
                assert_eq!(out, reference(available, proposal));
            }
        }
        // Center first yields one. Four corners are also feasible.
        assert_eq!(repair(board(511), board(16)), board(16));
        assert_eq!(repair(board(511), board(325)), board(325));
    }
}

#[test]
fn full_board_order() {
    let mut state = 0x752d_u32;
    let mut next = || {
        core::array::from_fn(|_| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state >> 16) as u16
        })
    };
    for (a, p) in [([u16::MAX; 18], [0; 18]), ([0; 18], [u16::MAX; 18])]
        .into_iter()
        .chain((0..1024).map(|_| (next(), next())))
    {
        let out = repair(a, p);
        check(a, p, out);
        assert_eq!(out, reference(a, p));
    }
}

// Exactly the taken vertices leave. They are pairwise joined, and any vertex that stays lacks
// an edge from one taken before it.
fn check_clique<const N: usize>(near: [[u64; 2]; N], base: usize, before: [u64; 2]) {
    let bit = |word: [u64; 2], v: usize| word[v / 64] >> (v % 64) & 1 == 1;
    let mut rest = before;
    let mut common = [u64::MAX; 2];
    let size = clique(&mut rest, &mut common, |v| &near[v - base]);
    let mut taken = 0;
    for i in 0..N {
        let v = base + i;
        let left = bit(before, v) && !bit(rest, v);
        assert!(!bit(rest, v) || bit(before, v));
        let mut joined = true;
        for j in 0..i {
            let u = base + j;
            if bit(before, u) && !bit(rest, u) && !bit(near[j], v) {
                joined = false;
            }
        }
        assert!(left == (bit(before, v) && joined));
        taken += usize::from(left);
    }
    assert!(size == taken);
}

// Five vertices on both sides of a word boundary, any candidates among them and any rows.
#[cfg(kani)]
#[kani::proof]
#[kani::unwind(7)]
fn clique_across_words() {
    let near = kani::any();
    let some: u64 = kani::any();
    kani::assume(some < 32);
    check_clique::<5>(near, 62, [some << 62, some >> 2]);
}

#[test]
fn every_small_clique() {
    // All graphs on five vertices, all candidates among them and three places.
    for graph in 0..1u64 << 10 {
        let mut near = [0u64; 5];
        let mut k = 0;
        for i in 0..5 {
            for j in 0..i {
                near[i] |= (graph >> k & 1) << j;
                near[j] |= (graph >> k & 1) << i;
                k += 1;
            }
        }
        for some in 0..32u64 {
            for base in [0, 62, 70] {
                let place = |bits: u64| {
                    let all = u128::from(bits) << base;
                    [all as u64, (all >> 64) as u64]
                };
                check_clique::<5>(near.map(place), base, place(some));
            }
        }
    }
}

// The six pairs of four vertices. Bit e of `edges` says whether pair e is an edge.
const PAIRS: [(u32, u32); 6] = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];

fn links(edges: u8) -> ([[Link; 3]; 4], [usize; 4]) {
    let mut near = [[(0, 0); 3]; 4];
    let mut len = [0; 4];
    for (e, &(a, b)) in PAIRS.iter().enumerate() {
        if edges >> e & 1 == 1 {
            near[a as usize][len[a as usize]] = (b, e as u32);
            len[a as usize] += 1;
            near[b as usize][len[b as usize]] = (a, e as u32);
            len[b as usize] += 1;
        }
    }
    (near, len)
}

// The score of each vertex: the weights of its edges into the set.
fn scores(edges: u8, weights: &[u64], inside: &[u8]) -> [u64; 4] {
    let mut score = [0; 4];
    for (e, &(a, b)) in PAIRS.iter().enumerate() {
        let (a, b) = (a as usize, b as usize);
        if edges >> e & 1 == 1 {
            if inside[b] == 1 {
                score[a] += weights[e];
            }
            if inside[a] == 1 {
                score[b] += weights[e];
            }
        }
    }
    score
}

// The edges with both ends in the set, as bits.
fn in_set(edges: u8, inside: &[u8]) -> u8 {
    let mut mask = 0;
    for (e, &(a, b)) in PAIRS.iter().enumerate() {
        if edges >> e & 1 == 1 && inside[a as usize] == 1 && inside[b as usize] == 1 {
            mask |= 1 << e;
        }
    }
    mask
}

// Whether the first `count` places of `list` hold the edges with both ends in the set, each once.
fn lists_set(edges: u8, inside: &[u8], list: &[u32], count: usize) -> bool {
    let mask = in_set(edges, inside);
    let mut seen = 0u8;
    for &e in &list[..count] {
        if e >= 6 || mask >> e & 1 == 0 || seen >> e & 1 == 1 {
            return false;
        }
        seen |= 1 << e;
    }
    seen == mask
}

// Every vertex is in or out, every score adds up the weights of the vertex's edges into the set,
// and the list holds each edge with both ends in the set once, at its place.
fn check_tally(edges: u8, weights: &[u64], tally: &Tally) {
    let expected = scores(edges, weights, &tally.inside[..]);
    // One vertex at a time: comparing whole slices would make Kani unwind memcmp byte by byte.
    for v in 0..4 {
        assert!(tally.inside[v] <= 1 && tally.score[v] == expected[v]);
    }
    assert!(lists_set(
        edges,
        &tally.inside[..],
        &tally.list[..],
        tally.count
    ));
    for i in 0..tally.count {
        assert!(tally.place[tally.list[i] as usize] as usize == i);
    }
}

// One move: a vertex goes in or out, or the edges in the set get one heavier. A vertex that moves
// tells of each neighbor once, with its new score and whether it is in the set, and exactly the
// edges in the set get heavier. Afterwards the tally is as `check_tally` says.
fn one_move(edges: u8, weights: &mut [u64; 6], tally: &mut Tally, step: u8) {
    let (near, len) = links(edges);
    if step < 4 {
        let v = step as usize;
        let mut heard = [None; 4];
        tally.toggle(v, &near[v][..len[v]], &weights[..], |u, s, joined| {
            assert!(heard[u].is_none());
            heard[u] = Some((s, joined));
        });
        for u in 0..4 {
            let neighbor = near[v][..len[v]].iter().any(|l| l.0 as usize == u);
            let now = Some((tally.score[u], tally.inside[u] == 1));
            assert!(heard[u] == if neighbor { now } else { None });
        }
    } else {
        let before = *weights;
        tally.heavier(&PAIRS, &mut weights[..]);
        for (e, &(a, b)) in PAIRS.iter().enumerate() {
            let both = tally.inside[a as usize] + tally.inside[b as usize] == 2;
            assert!(weights[e] == before[e] + u64::from(edges >> e & 1 == 1 && both));
        }
    }
    check_tally(edges, &weights[..], tally);
}

// One move from a tally that is as `check_tally` says: the first `count` places of `list` hold
// the edges in the set in any order, and the other places of `list` and `place` hold anything.
// The tally is as `check_tally` says again afterwards, and a set without edges starts so, so it
// stays so for any number of moves.
fn tally_step(
    edges: u8,
    mut inside: [u8; 4],
    mut weights: [u64; 6],
    mut list: [u32; 6],
    mut place: [u32; 6],
    count: usize,
    step: u8,
) {
    for i in 0..count {
        place[list[i] as usize] = i as u32;
    }
    let mut score = scores(edges, &weights, &inside);
    let mut tally = Tally {
        inside: &mut inside,
        score: &mut score,
        list: &mut list,
        place: &mut place,
        count,
    };
    one_move(edges, &mut weights, &mut tally, step);
}

// Any graph on four vertices, any set, any weights below 2³², any order of the edges in the set,
// anything in the other places and any move.
#[cfg(kani)]
#[kani::proof]
#[kani::unwind(7)]
fn weighted_tally() {
    let edges: u8 = kani::any();
    let inside: [u8; 4] = kani::any();
    let weights: [u64; 6] = kani::any();
    let list: [u32; 6] = kani::any();
    let place: [u32; 6] = kani::any();
    let count: usize = kani::any();
    let step: u8 = kani::any();
    kani::assume(edges < 64 && step < 5 && inside.iter().all(|&x| x <= 1));
    kani::assume(weights.iter().all(|&w| w < 1 << 32));
    kani::assume(count <= 6 && lists_set(edges, &inside, &list, count));
    tally_step(edges, inside, weights, list, place, count, step);
}

// Every order of the edges in `mask` after the first `count` places of `list`.
#[cfg(test)]
fn orders(mask: u8, list: [u32; 6], count: usize, each: &mut impl FnMut([u32; 6], usize)) {
    if mask == 0 {
        return each(list, count);
    }
    for e in 0..6 {
        if mask >> e & 1 == 1 {
            let mut next = list;
            next[count] = e;
            orders(mask & !(1 << e), next, count + 1, each);
        }
    }
}

// The proof's move from every graph, set and order on four vertices, with three sets of weights.
#[test]
fn every_tally_step() {
    let mut steps = 0;
    for edges in 0..64 {
        for code in 0..16u8 {
            let inside = [0, 1, 2, 3].map(|v| code >> v & 1);
            let mask = in_set(edges, &inside);
            for weights in [
                [1; 6],
                [3, 0, 2, 1, 3, 2],
                [1 << 31, 7, (1 << 32) - 1, 0, 1 << 20, 5],
            ] {
                orders(mask, [9; 6], 0, &mut |list, count| {
                    assert!(lists_set(edges, &inside, &list, count));
                    for step in 0..5 {
                        tally_step(edges, inside, weights, list, [9; 6], count, step);
                        steps += 1;
                    }
                });
            }
        }
    }
    assert!(steps == 47_595);
}

// Four moves from the empty set, each checked as `one_move` says.
#[cfg(test)]
fn tally_moves(edges: u8, mut weights: [u64; 6], moves: [u8; 4]) {
    let (mut inside, mut score) = ([0; 4], [0; 4]);
    let (mut list, mut place) = ([0; 6], [0; 6]);
    let mut tally = Tally {
        inside: &mut inside,
        score: &mut score,
        list: &mut list,
        place: &mut place,
        count: 0,
    };
    for &step in &moves {
        one_move(edges, &mut weights, &mut tally, step);
    }
}

#[test]
fn every_small_tally() {
    for edges in 0..64 {
        for weights in [[1, 1, 1, 1, 1, 1], [3, 0, 2, 1, 3, 2]] {
            for code in 0..625u32 {
                let moves = [0, 1, 2, 3].map(|i| (code / 5u32.pow(i) % 5) as u8);
                tally_moves(edges, weights, moves);
            }
        }
    }
}
