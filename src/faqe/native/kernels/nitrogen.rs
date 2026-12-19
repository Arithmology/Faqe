#![forbid(unsafe_code)]

// Reference occupies orbitals 0..5. Doubles remove two occupied orbitals
// and insert two distinct virtuals. Ordered pairs give unique determinants.
pub fn double(i: usize, j: usize, a: usize, b: usize) -> Option<u16> {
    if i >= j || j >= 5 || a < 5 || a >= b || b >= 16 {
        return None;
    }
    Some(31 ^ (1 << i) ^ (1 << j) ^ (1 << a) ^ (1 << b))
}

pub fn select(eps: &[f64], eri: &[u8], out: &mut [u16]) -> bool {
    if eps.len() != 16 || eri.len() != 11 * 5 * 11 * 5 * 8 || out.is_empty() || out.len() > 606 {
        return false;
    }
    let integral = |a: usize, i: usize, b: usize, j: usize| {
        let at = (((a - 5) * 5 + i) * 55 + (b - 5) * 5 + j) * 8;
        let mut bytes = [0; 8];
        bytes.copy_from_slice(&eri[at..at + 8]);
        f64::from_ne_bytes(bytes)
    };
    let mut rank = [(0.0, 0u16); 550];
    let mut used = 0;
    for i in 0..5 {
        for j in i + 1..5 {
            for a in 5..16 {
                for b in a + 1..16 {
                    let den = 0.01 + (eps[i] + eps[j] - eps[a] - eps[b]).abs();
                    let score = (integral(a, i, b, j) - integral(b, i, a, j)).abs() / den;
                    let determinant = match double(i, j, a, b) {
                        Some(x) => x,
                        None => return false,
                    };
                    rank[used] = (score, determinant);
                    used += 1;
                }
            }
        }
    }
    rank.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
    let singles = (0..5).flat_map(|i| (5..16).map(move |a| 31 ^ (1 << i) ^ (1 << a)));
    let strings = core::iter::once(31)
        .chain(singles)
        .chain(rank.iter().map(|x| x.1));
    for (target, value) in out.iter_mut().zip(strings) {
        *target = value;
    }
    out.sort_unstable();
    true
}
