#![forbid(unsafe_code)]

// Boolean Möbius inversion. After pass j each position contains the XOR
// over submasks of its low j+1 bits, with the remaining bits unchanged.
pub fn transform(table: &mut [u8]) -> bool {
    if !(2..=4096).contains(&table.len()) || !table.len().is_power_of_two() {
        return false;
    }
    let mut stride = 1;
    while stride < table.len() {
        for block in table.chunks_exact_mut(2 * stride) {
            let (lo, hi) = block.split_at_mut(stride);
            for (x, y) in hi.iter_mut().zip(lo) {
                *x ^= *y;
            }
        }
        stride *= 2;
    }
    true
}
