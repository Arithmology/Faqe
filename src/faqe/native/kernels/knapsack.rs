#![forbid(unsafe_code)]

// Test all capacities before spending any of them. A rejected item must
// leave every resource intact. The packed row contains native u64 values.
pub fn spend(remaining: &mut [u64], row: &[u8]) -> bool {
    if remaining.len() > 512 || row.len() != 8 * remaining.len() {
        return false;
    }
    let costs = || {
        row.chunks_exact(8).map(|w| {
            let mut bytes = [0; 8];
            bytes.copy_from_slice(w);
            u64::from_ne_bytes(bytes)
        })
    };
    if remaining.iter().zip(costs()).any(|(&r, w)| w > r) {
        return false;
    }
    for (r, w) in remaining.iter_mut().zip(costs()) {
        *r -= w;
    }
    true
}

// Process one candidate at a time in stable density order, proposed first.
pub fn repair(x: &[u8], costs: &[u8], capacity: &[u64], order: &[usize], out: &mut [u8]) -> bool {
    let (n, m) = (order.len(), capacity.len());
    if !(1..=512).contains(&n)
        || !(1..=512).contains(&m)
        || costs.len() != 8 * m * n
        || x.len() != out.len()
        || x.len() % n != 0
    {
        return false;
    }
    let mut seen = [false; 512];
    for &i in order {
        if i >= n || seen[i] {
            return false;
        }
        seen[i] = true;
    }
    let mut scratch = [0; 512];
    let remaining = &mut scratch[..m];
    for (proposal, y) in x.chunks_exact(n).zip(out.chunks_exact_mut(n)) {
        remaining.copy_from_slice(capacity);
        for take in [1, 0] {
            for &i in order {
                if proposal[i] == take {
                    y[i] = spend(remaining, &costs[8 * m * i..8 * m * (i + 1)]) as u8;
                } else if proposal[i] > 1 {
                    return false;
                }
            }
        }
    }
    true
}
