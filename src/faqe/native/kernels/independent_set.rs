#![forbid(unsafe_code)]

//! Greedy repair on the 18 × 11 king lattice and cliques of any graph. See
//! docs/algorithms/independent_set.md.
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

// Take a clique out of `rest`: its first vertex, then every later one next to all those taken
// before it. Returns the size. Vertex v is bit v % 64 of word v / 64, and row(v) holds its
// neighbors in the same way. `common` is scratch space of the same length.
pub(crate) fn clique<'a>(
    rest: &mut [u64],
    common: &mut [u64],
    row: impl Fn(usize) -> &'a [u64],
) -> usize {
    common.copy_from_slice(rest);
    let mut size = 0;
    for i in 0..common.len() {
        while common[i] != 0 {
            let bit = common[i] & common[i].wrapping_neg();
            rest[i] ^= bit;
            common[i] ^= bit;
            let near = row(64 * i + bit.trailing_zeros() as usize);
            for (c, r) in common[i..].iter_mut().zip(&near[i..]) {
                *c &= r;
            }
            size += 1;
        }
    }
    size
}
