#![forbid(unsafe_code)]

// Expand a uniform support rank to a measurement. The first set bit of
// the supplied mask is dependent. All lower positions stay in order.
pub fn word(rank: u32, period: u32) -> u32 {
    if period == 0 {
        return rank;
    }
    let pivot = period & period.wrapping_neg();
    let low = rank & (pivot - 1);
    let expanded = ((rank ^ low) << 1) | low;
    expanded | (pivot * ((expanded & period).count_ones() & 1))
}
