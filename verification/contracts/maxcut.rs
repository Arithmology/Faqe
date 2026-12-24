#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/faqe/native/kernels/maxcut.rs"]
mod kernel;
use kernel::{active, eliminate, flip, merge, retreat, winning_lanes, Link, Table, NEAR};

// Scalar oracle for a single candidate. Enumerate sufficient sets by number.
fn wins(bad: [u64; 3], winners: u8, lane: usize) -> bool {
    let mut pattern = 0u8;
    for i in 0..3 {
        pattern |= ((bad[i] >> lane) as u8 & 1) << i;
    }
    (1..8).any(|s| winners & (1 << s) != 0 && s & pattern == s)
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(9)]
fn packed_decisions() {
    let remaining: usize = kani::any();
    let lane: usize = kani::any();
    kani::assume(lane < 64);
    let bad = kani::any();
    let winners = kani::any();
    let bit = 1u64 << lane;
    let mask = active(remaining);
    assert!((mask & bit != 0) == (lane < remaining));
    let flips = winning_lanes(bad, winners, mask);
    assert!((flips & bit != 0) == (lane < remaining && wins(bad, winners, lane)));
}

// Add up the gain, every edge and every table for one side of the eliminated vertex, from the
// definition.
fn total(weights: &[i128], gain: i128, tables: &[Table], s: usize, side: usize) -> i128 {
    let mut sum = if side == 1 { gain } else { 0 };
    for (j, w) in weights.iter().enumerate() {
        if (s >> j) & 1 != side {
            sum += w;
        }
    }
    for t in tables {
        let mut i = side;
        for j in 0..weights.len() {
            i += ((s >> j) & 1) * t.bit[j];
        }
        sum += t.best[i];
    }
    sum
}

// Two neighbors remain. One table depends on both, either or neither of them.
#[cfg(kani)]
#[kani::proof]
#[kani::unwind(12)]
fn better_side() {
    let mut x = [0i128; 10];
    for v in &mut x {
        *v = kani::any::<i8>() as i128;
    }
    let mut bit = [0; NEAR];
    (bit[0], bit[1]) = match kani::any::<u8>() {
        0 => (2, 4),
        1 => (4, 2),
        2 => (2, 0),
        3 => (0, 2),
        _ => (0, 0),
    };
    let mut tables = [Table {
        best: &x[2..],
        bit,
        at: 0,
    }];
    let mut best = [0; 4];
    let mut sides = [0];
    let gain = kani::any::<i8>() as i128;
    eliminate(&x[..2], gain, &mut tables, &mut best, &mut sides);
    let s: usize = kani::any();
    kani::assume(s < 4);
    let side = (sides[0] >> s) as usize & 1;
    assert!(best[s] == total(&x[..2], gain, &tables, s, side));
    assert!(best[s] >= total(&x[..2], gain, &tables, s, 1 - side));
}

// Twice the weight of a cut from the definition, since every edge is listed at both ends.
fn doubled<'a>(near: impl Fn(usize) -> &'a [Link], x: &[u8]) -> i64 {
    let mut sum = 0;
    for v in 0..x.len() {
        for &(u, w) in near(v) {
            if x[u as usize] != x[v] {
                sum += w;
            }
        }
    }
    sum
}

// What moving a vertex adds: the edges to its own side, less those that cross already.
fn gain(near: &[Link], x: &[u8], v: usize) -> i64 {
    let mut sum = 0;
    for &(u, w) in near {
        sum += if x[u as usize] == x[v] { w } else { -w };
    }
    sum
}

// Moving one vertex changes the cut by its gain and leaves every gain exact.
fn check_flip<'a, const N: usize>(
    near: impl Fn(usize) -> &'a [Link] + Copy,
    before: [u8; N],
    v: usize,
) {
    let mut x = before;
    let mut gains: [i64; N] = core::array::from_fn(|u| gain(near(u), &x, u));
    let won = gains[v];
    flip(v, near(v), &mut x, &mut gains);
    assert!(doubled(near, &x) == doubled(near, &before) + 2 * won);
    for u in 0..N {
        assert!((x[u] != before[u]) == (u == v));
        assert!(gains[u] == gain(near(u), &x, u));
    }
}

// The connected set of changed vertices that v belongs to, from the definition.
fn connected<'a, const N: usize>(
    near: impl Fn(usize) -> &'a [Link],
    first: [u8; N],
    second: [u8; N],
    v: usize,
) -> [bool; N] {
    let mut set = [false; N];
    set[v] = true;
    for _ in 0..N {
        for u in 0..N {
            if first[u] != second[u] && near(u).iter().any(|&(t, _)| set[t as usize]) {
                set[u] = true;
            }
        }
    }
    set
}

// The whole set of v moves back to its old side and is listed, and nothing else moves. Every
// gain stays exact, and the cut grows by the amount returned.
fn check_retreat<'a, const N: usize>(
    near: impl Fn(usize) -> &'a [Link] + Copy,
    first: [u8; N],
    second: [u8; N],
    v: usize,
) {
    let set = connected(near, first, second, v);
    let mut x = second;
    let mut gains: [i64; N] = core::array::from_fn(|u| gain(near(u), &x, u));
    let mut list = [0; N];
    let (size, won) = retreat(v, near, &first, &mut x, &mut gains, &mut list);
    assert!(doubled(near, &x) == doubled(near, &second) + 2 * won);
    let mut members = 0;
    for u in 0..N {
        assert!(x[u] == if set[u] { first[u] } else { second[u] });
        assert!(gains[u] == gain(near(u), &x, u));
        if set[u] {
            members += 1;
            assert!((0..N).any(|i| i < size && list[i] as usize == u));
        }
    }
    assert!(members == size);
}

// Every vertex keeps one of its two sides, every gain stays exact, and neither cut was
// larger. Returns twice the weight of the result.
fn check_merge<'a, const N: usize>(
    near: impl Fn(usize) -> &'a [Link] + Copy,
    first: [u8; N],
    second: [u8; N],
) -> i64 {
    let (mut old, mut new) = (first, second);
    let mut gains: [i64; N] = core::array::from_fn(|v| gain(near(v), &new, v));
    merge(near, &mut old, &mut new, &mut gains, &mut [0; N]);
    for v in 0..N {
        assert!(old[v] == new[v]);
        assert!(new[v] == first[v] || new[v] == second[v]);
        assert!(gains[v] == gain(near(v), &new, v));
    }
    let size = doubled(near, &new);
    assert!(size >= doubled(near, &first) && size >= doubled(near, &second));
    size
}

// Four vertices in a ring. Changed vertices can form one connected set or two.
#[cfg(kani)]
fn ring() -> [[Link; 2]; 4] {
    let w: [i64; 4] = core::array::from_fn(|_| (kani::any::<i8>() >> 4) as i64);
    core::array::from_fn(|v| {
        [
            ((v as u32 + 1) % 4, w[v]),
            ((v as u32 + 3) % 4, w[(v + 3) % 4]),
        ]
    })
}

#[cfg(kani)]
fn sides() -> [u8; 4] {
    core::array::from_fn(|_| kani::any::<bool>() as u8)
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(5)]
fn exact_gains() {
    let near = ring();
    let v: usize = kani::any();
    kani::assume(v < 4);
    check_flip(|v| &near[v][..], sides(), v);
}

// The ring looks the same from every vertex, so the sets of vertex 0 are enough.
#[cfg(kani)]
#[kani::proof]
#[kani::unwind(5)]
fn whole_set_back() {
    let near = ring();
    let (first, second) = (sides(), sides());
    kani::assume(first[0] != second[0]);
    check_retreat(|v| &near[v][..], first, second, 0);
}

#[test]
fn merging() {
    let mut state = 8227u64;
    let mut draw = |k: usize| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (state >> 33) as usize % k
    };
    const N: usize = 10;
    for case in 0..2000 {
        // From no edges to many, with parallel edges, weights of zero and weights near 2^44.
        let mut list = [[(0, 0); 40]; N];
        let mut size = [0; N];
        for _ in 0..case % 21 {
            let u = draw(N);
            let v = (u + 1 + draw(N - 1)) % N;
            let w = (draw(9) as i64 - 4) << (case % 3 * 21);
            for (a, b) in [(u, v), (v, u)] {
                list[a][size[a]] = (b as u32, w);
                size[a] += 1;
            }
        }
        let near = |v: usize| &list[v][..size[v]];
        let [first, second] = [0; 2].map(|_| [0; N].map(|_: u8| draw(2) as u8));
        check_flip(near, first, case % N);
        if let Some(v) = (0..N).find(|v| first[*v] != second[*v]) {
            check_retreat(near, first, second, v);
        }
        let found = check_merge(near, first, second);
        // Name each connected set of changed vertices after its lowest vertex.
        let name: [usize; N] = core::array::from_fn(|v| {
            let set = connected(near, first, second, v);
            (0..N).find(|u| set[*u]).unwrap()
        });
        // The result is the best of all choices that change whole sets.
        let mut best = i64::MIN;
        for choice in 0..1 << N {
            let x = core::array::from_fn::<u8, N, _>(|v| {
                if (choice >> name[v]) & 1 == 1 {
                    second[v]
                } else {
                    first[v]
                }
            });
            best = best.max(doubled(near, &x));
        }
        assert_eq!(found, best);
    }
}

#[test]
fn elimination() {
    // Up to seven remaining neighbors, more than one word of sides, and up to three tables
    // over arbitrary neighbors in arbitrary index order.
    let mut state = 741u64;
    let mut draw = |k: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (state >> 33) % k
    };
    for case in 0..600 {
        let near = case % 8;
        let mut x = [[0i128; 256]; 4];
        for v in x.iter_mut().flatten() {
            *v = (draw(2001) as i128 - 1000) << (case % 100);
        }
        let mut bits = [[0; NEAR]; 3];
        for bit in &mut bits {
            // Hand out the index bits in a random order, skipping some neighbors.
            let mut next = 2;
            for step in 0..near {
                let j = (step * 5 + case) % 7 % near;
                if bit[j] == 0 && draw(3) > 0 {
                    bit[j] = next;
                    next *= 2;
                }
            }
        }
        let count = draw(4) as usize;
        let make = |k: usize| Table {
            best: &x[k],
            bit: bits[k],
            at: 0,
        };
        let mut tables = [make(0), make(1), make(2)];
        let mut best = [0; 128];
        let mut sides = [0; 2];
        let (weights, gain) = (&x[3][..near], x[3][near]);
        eliminate(
            weights,
            gain,
            &mut tables[..count],
            &mut best[..1 << near],
            &mut sides,
        );
        for s in 0..1 << near {
            let [zero, one] = [0, 1].map(|side| total(weights, gain, &tables[..count], s, side));
            assert_eq!(best[s], zero.max(one));
            assert_eq!((sides[s / 64] >> (s % 64)) & 1 == 1, one > zero);
        }
    }
}

#[test]
fn oracle() {
    // All eight possible local configurations repeated across the batch.
    let bad = [
        0xaaaa_aaaa_aaaa_aaaa,
        0xcccc_cccc_cccc_cccc,
        0xf0f0_f0f0_f0f0_f0f0,
    ];
    for winners in 0..=u8::MAX {
        for remaining in 0..=65 {
            let mut expected = 0;
            for k in 0..remaining.min(64) {
                if wins(bad, winners, k) {
                    expected |= 1u64 << k;
                }
            }
            assert_eq!(winning_lanes(bad, winners, active(remaining)), expected);
        }
    }
}
