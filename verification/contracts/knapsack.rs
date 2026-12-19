#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/faqe/native/kernels/knapsack.rs"]
mod kernel;

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(5)]
fn atomic_spend() {
    let a: [u64; 2] = kani::any();
    let c: [u64; 2] = kani::any();
    let mut row = [0; 16];
    row[..8].copy_from_slice(&c[0].to_ne_bytes());
    row[8..].copy_from_slice(&c[1].to_ne_bytes());
    let mut r = a;
    let ok = kernel::spend(&mut r, &row);
    assert!(ok == (a[0] >= c[0] && a[1] >= c[1]));
    for i in 0..2 {
        assert!(r[i] == if ok { a[i] - c[i] } else { a[i] });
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
