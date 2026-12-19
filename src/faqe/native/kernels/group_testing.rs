#![forbid(unsafe_code)]

// Verify the entire OR promise. Every new high half either duplicates
// the previous truth table or is identically one.
pub fn mask(data: &[u8]) -> Option<u16> {
    if !(2..=4096).contains(&data.len()) || !data.len().is_power_of_two() || data[0] != 0 {
        return None;
    }
    let mut answer = 0;
    let mut bit = 1;
    while bit < data.len() {
        let half = &data[bit..2 * bit];
        if data[bit] == 1 {
            if half.iter().any(|&v| v != 1) {
                return None;
            }
            answer |= bit;
        } else if half != &data[..bit] {
            return None;
        }
        bit *= 2;
    }
    Some(answer as u16)
}

// The zero bin accounts for all but 2^k - 1 equal nonzero masses.
// Ordinal bits deposit into the corresponding active positions, low first.
pub fn draw(mut active: u16, u: f64) -> u16 {
    let k = active.count_ones();
    if k == 0 {
        return 0;
    }
    let scale = 1u32 << (2 * k - 2);
    let ordinal = (u * scale as f64) as u32;
    let mut rank = ordinal.saturating_add(1 << k).saturating_sub(scale);
    let mut result = 0;
    while rank != 0 && active != 0 {
        if rank & 1 != 0 {
            result |= active & active.wrapping_neg();
        }
        active &= active - 1;
        rank >>= 1;
    }
    result
}
