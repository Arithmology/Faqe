#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/faqe/native/kernels/independent_set.rs"]
mod kernel;
use kernel::{clique, repair, Mask};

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
