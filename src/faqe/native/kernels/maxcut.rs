#![forbid(unsafe_code)]

//! Bit-parallel MaxCut batches. See docs/algorithms/maxcut.md.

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
