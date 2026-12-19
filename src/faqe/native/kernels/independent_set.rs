#![forbid(unsafe_code)]

//! Greedy repair on the 18 × 11 king lattice. See docs/algorithms/independent_set.md.
pub(crate) type Mask = [u16; 18];
pub(crate) const ROWS: u16 = (1 << 11) - 1;

fn neighbors(rows: u16) -> u16 {
    rows | rows << 1 | rows >> 1
}

// Only the low 11 rows exist. Pick eligible rows in increasing order.
// The remaining set excludes the closed neighborhood of every earlier pick.
pub(crate) fn select(mut remaining: u16) -> u16 {
    remaining &= ROWS;
    let mut selected = 0;
    while remaining != 0 {
        let bit = remaining & remaining.wrapping_neg();
        selected |= bit;
        let next = remaining & !neighbors(bit);
        debug_assert!(next < remaining);
        remaining = next;
    }
    selected
}

// Available sites first follow the proposal, then fill in column/row order.
// Each of the 36 visits updates exactly three padded columns. On exit
// every available site is either selected or adjacent to a selected site.
pub(crate) fn repair(available: Mask, proposal: Mask) -> Mask {
    let mut out = [0; 18];
    let mut blocked = [0; 20];
    for take in [true, false] {
        for c in 0..18 {
            let priority = if take { proposal[c] } else { !proposal[c] };
            let rows = select(available[c] & priority & !blocked[c + 1]);
            out[c] |= rows;
            let block = neighbors(rows);
            for column in &mut blocked[c..c + 3] {
                *column |= block;
            }
        }
    }
    out
}
