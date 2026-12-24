#![forbid(unsafe_code)]

// A packed row contains native u64 values.
fn costs(row: &[u8]) -> impl Iterator<Item = u64> + '_ {
    row.chunks_exact(8).map(|w| {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(w);
        u64::from_ne_bytes(bytes)
    })
}

// Test all capacities before spending any of them. A rejected item must
// leave every resource intact.
pub fn spend(remaining: &mut [u64], row: &[u8]) -> bool {
    if remaining.len() > 512 || row.len() != 8 * remaining.len() {
        return false;
    }
    if remaining.iter().zip(costs(row)).any(|(&r, w)| w > r) {
        return false;
    }
    for (r, w) in remaining.iter_mut().zip(costs(row)) {
        *r -= w;
    }
    true
}

// What is left of an item's value after paying for all it uses. Unless a price is negative,
// no packing is worth more than the price of all capacity plus every positive gain.
pub fn gain(value: i128, prices: &[i128], row: &[u8]) -> i128 {
    let paid = prices.iter().zip(costs(row));
    paid.fold(value, |left, (&p, w)| left - p * i128::from(w))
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
