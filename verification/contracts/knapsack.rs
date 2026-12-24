#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/faqe/native/kernels/knapsack.rs"]
mod kernel;

fn row(costs: [u64; 2]) -> [u8; 16] {
    let mut row = [0; 16];
    row[..8].copy_from_slice(&costs[0].to_ne_bytes());
    row[8..].copy_from_slice(&costs[1].to_ne_bytes());
    row
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(5)]
fn atomic_spend() {
    let a: [u64; 2] = kani::any();
    let c: [u64; 2] = kani::any();
    let mut r = a;
    let ok = kernel::spend(&mut r, &row(c));
    assert!(ok == (a[0] >= c[0] && a[1] >= c[1]));
    for i in 0..2 {
        assert!(r[i] == if ok { a[i] - c[i] } else { a[i] });
    }
}

// If two items fit, they are worth at most the price of all capacity plus the positive gains.
// This covers all amounts and prices below eight.
#[cfg(kani)]
#[kani::proof]
#[kani::unwind(5)]
fn bound() {
    let small = || u64::from(kani::any::<u8>() & 7);
    let capacity = [small(), small()];
    let prices = [small(), small()].map(i128::from);
    let mut most = prices[0] * i128::from(capacity[0]) + prices[1] * i128::from(capacity[1]);
    let (mut used, mut worth) = ([0; 2], 0);
    for _ in 0..2 {
        let (value, costs) = (i128::from(small()), [small(), small()]);
        most += kernel::gain(value, &prices, &row(costs)).max(0);
        if kani::any() {
            worth += value;
            used = [used[0] + costs[0], used[1] + costs[1]];
        }
    }
    kani::assume(used[0] <= capacity[0] && used[1] <= capacity[1]);
    assert!(worth <= most);
}

#[test]
fn bounds() {
    // Every choice of five items, with amounts from tiny to beyond the limit.
    let mut state = 741u64;
    let mut draw = |k: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (state >> 20) % k
    };
    for case in 0..30_000 {
        let top = [3, 1000, 2_000_000_000_000][case % 3];
        let capacity = [draw(2 * top), draw(2 * top)];
        let prices = [draw(top), draw(top)].map(i128::from);
        let items = [(); 5].map(|_| [draw(top), draw(top), draw(top)]);
        let mut most = prices[0] * i128::from(capacity[0]) + prices[1] * i128::from(capacity[1]);
        for [value, a, b] in items {
            let value = i128::from(value);
            let gain = kernel::gain(value, &prices, &row([a, b]));
            let price = prices[0] * i128::from(a) + prices[1] * i128::from(b);
            assert_eq!(gain, value - price);
            most += gain.max(0);
        }
        for chosen in 0..32 {
            let mut sums = [0; 3];
            for (j, item) in items.iter().enumerate() {
                if chosen >> j & 1 == 1 {
                    sums = [0, 1, 2].map(|i| sums[i] + item[i]);
                }
            }
            let fits = sums[1] <= capacity[0] && sums[2] <= capacity[1];
            assert!(!fits || i128::from(sums[0]) <= most);
        }
    }
}

#[test]
fn oracle() {
    let mut costs = [0; 48];
    for (i, cost) in [4u64, 1, 3, 3, 2, 1].iter().enumerate() {
        costs[8 * i..8 * i + 8].copy_from_slice(&cost.to_ne_bytes());
    }
    for p in 0u8..8 {
        for a in 0..10 {
            for b in 0..6 {
                let x = [p & 1, (p >> 1) & 1, p >> 2];
                let mut out = [0; 3];
                assert!(kernel::repair(&x, &costs, &[a, b], &[1, 2, 0], &mut out));
                // First feasible lexicographic optimum under the two-pass priority.
                let mut best = (0, [0u8; 3]);
                for i in 0..=1u64 {
                    for j in 0..=1u64 {
                        for k in 0..=1u64 {
                            if 4 * i + 3 * j + 2 * k <= a && i + 3 * j + k <= b {
                                let v = [i as u8, j as u8, k as u8];
                                let priority = |idx: usize| v[idx] << (3 * x[idx]);
                                best =
                                    best.max((4 * priority(1) + 2 * priority(2) + priority(0), v));
                            }
                        }
                    }
                }
                assert_eq!(out, best.1);
            }
        }
    }
}
