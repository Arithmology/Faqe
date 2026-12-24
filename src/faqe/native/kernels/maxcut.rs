#![forbid(unsafe_code)]

//! Bit-parallel MaxCut batches, exact vertex elimination and the moves of the annealing. See
//! docs/algorithms/maxcut.md.

// Bit k is active exactly when k < remaining, including empty and partial batches.
pub(crate) fn active(remaining: usize) -> u64 {
    if remaining >= 64 {
        u64::MAX
    } else {
        (1u64 << remaining) - 1
    }
}

// For degree <= 3, bit s names a sufficient nonempty set of unsatisfied
// incident edges. Union the matching lanes without touching inactive ones.
// Clearing the lowest set bit decreases each mask (at most 7 × 3 steps).
pub(crate) fn winning_lanes(bad: [u64; 3], winners: u8, active: u64) -> u64 {
    let mut pending = winners & !1;
    let mut flip = 0;
    while pending != 0 {
        let mut subset = pending.trailing_zeros();
        pending &= pending - 1;
        let mut group = active;
        while subset != 0 {
            group &= bad[subset.trailing_zeros() as usize];
            subset &= subset - 1;
        }
        flip |= group;
    }
    flip
}

// Most neighbors a vertex may still have when it is eliminated.
pub(crate) const NEAR: usize = 22;

/// The best total of some edges for every choice of sides of the vertices they still touch.
/// Bit zero of an index is the side of the vertex eliminated next. `bit[j]` is the index bit
/// of its j-th remaining neighbor, or zero if the table does not depend on that neighbor.
pub(crate) struct Table<'a> {
    pub(crate) best: &'a [i128],
    pub(crate) bit: [usize; NEAR],
    pub(crate) at: usize,
}

// Eliminate one vertex. Bit j of s is the side of its j-th remaining neighbor, which it is
// joined to by weights[j]. On side one it also adds its own gain. Every table depends on the
// vertex. best[s] becomes the largest total over its two sides and bit s of sides, which
// starts at zero, the side that gives it.
// A Gray code visits all 2^weights.len() values of s and moves one neighbor at a time.
#[allow(dead_code)]
pub(crate) fn eliminate(
    weights: &[i128],
    gain: i128,
    tables: &mut [Table],
    best: &mut [i128],
    sides: &mut [u64],
) {
    let all = gain + weights.iter().sum::<i128>();
    let (mut s, mut cut) = (0, 0);
    for step in 0..best.len() {
        if step > 0 {
            let j = step.trailing_zeros() as usize;
            s ^= 1 << j;
            cut += if (s >> j) & 1 == 1 {
                weights[j]
            } else {
                -weights[j]
            };
            for t in tables.iter_mut() {
                t.at ^= t.bit[j];
            }
        }
        let (mut zero, mut one) = (cut, all - cut);
        for t in tables.iter() {
            zero += t.best[t.at];
            one += t.best[t.at + 1];
        }
        best[s] = zero.max(one);
        if one > zero {
            sides[s / 64] |= 1 << (s % 64);
        }
    }
}

/// A neighbor and the weight of the edge to it.
#[allow(dead_code)]
pub(crate) type Link = (u32, i64);

// Move a vertex to the other side. gains[u] is what moving u adds to the cut, and stays exact.
#[allow(dead_code)]
pub(crate) fn flip(v: usize, near: &[Link], sides: &mut [u8], gains: &mut [i64]) {
    sides[v] ^= 1;
    gains[v] = -gains[v];
    for &(u, w) in near {
        let u = u as usize;
        gains[u] += if sides[u] == sides[v] { 2 * w } else { -2 * w };
    }
}

// Move v back to its old side, and with it every changed vertex connected to it through
// others. The list gets them all. Returns their number and what they add to the cut.
#[allow(dead_code)]
pub(crate) fn retreat<'a>(
    v: usize,
    near: impl Fn(usize) -> &'a [Link],
    old: &[u8],
    new: &mut [u8],
    gains: &mut [i64],
    list: &mut [u32],
) -> (usize, i64) {
    let mut won = gains[v];
    flip(v, near(v), new, gains);
    list[0] = v as u32;
    let (mut next, mut size) = (0, 1);
    while next < size {
        for &(u, _) in near(list[next] as usize) {
            let i = u as usize;
            if old[i] != new[i] {
                won += gains[i];
                flip(i, near(i), new, gains);
                list[size] = u;
                size += 1;
            }
        }
        next += 1;
    }
    (size, won)
}

// Two connected sets of changed vertices share no edge, so each can be judged alone. Take
// back every set whose change made the cut smaller. Both cuts end up equal, and at least as
// large as either was. The list needs one entry per vertex.
#[allow(dead_code)]
pub(crate) fn merge<'a>(
    near: impl Fn(usize) -> &'a [Link],
    old: &mut [u8],
    new: &mut [u8],
    gains: &mut [i64],
    list: &mut [u32],
) {
    for v in 0..old.len() {
        if old[v] == new[v] {
            continue;
        }
        let (size, won) = retreat(v, &near, old, new, gains, list);
        if won <= 0 {
            for &u in &list[..size] {
                let u = u as usize;
                flip(u, near(u), new, gains);
                old[u] = new[u];
            }
        }
    }
}
