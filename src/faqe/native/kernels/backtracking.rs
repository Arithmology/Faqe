#![forbid(unsafe_code)]

// Solve den * response = num in ascending powers. The diagonal is positive
// for a valid reflecting star. Each coefficient consumes only the fixed prefix.
pub fn response(a: &[u8], b: &[u8], weight: u32, out: &mut [u8]) -> bool {
    if a.len() != b.len()
        || a.len() != out.len()
        || a.len() % 8 != 0
        || !(16..=4096).contains(&a.len())
        || !(1..=12).contains(&weight)
    {
        return false;
    }
    let n = a.len() / 8;
    let mut den = [0.; 512];
    let value = |x: &[u8], i: usize| {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(&x[i * 8..i * 8 + 8]);
        f64::from_ne_bytes(bytes)
    };
    let mut prev = 0.;
    for i in 0..n {
        let current = (value(a, i) + value(b, i)) * weight as f64;
        let mut num = current + prev;
        den[i] = current - prev;
        if i < 2 {
            num += if i == 0 { 1. } else { -1. };
            den[i] += 1.;
        }
        prev = current;
        if den[0] <= 0. {
            return false;
        }
        let mut total = 0.;
        for j in 1..=i {
            total += den[j] * value(out, i - j);
        }
        let next = (num - total) / den[0];
        out[i * 8..i * 8 + 8].copy_from_slice(&next.to_ne_bytes());
    }
    true
}
