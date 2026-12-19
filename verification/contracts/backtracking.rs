#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/faqe/native/kernels/backtracking.rs"]
mod kernel;
use core::convert::TryInto;

fn solve(left: f64, right: f64, weight: u32) -> [f64; 2] {
    let mut a = [0; 16];
    a[..8].copy_from_slice(&1f64.to_ne_bytes());
    let mut b = a;
    a[8..].copy_from_slice(&left.to_ne_bytes());
    b[8..].copy_from_slice(&right.to_ne_bytes());
    let mut output = [0; 16];
    assert!(kernel::response(&a, &b, weight, &mut output));
    core::array::from_fn(|i| f64::from_ne_bytes(output[i * 8..i * 8 + 8].try_into().unwrap()))
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(5)]
fn two_step_reflection() {
    let marked: [bool; 2] = kani::any();
    let sign = |x: bool| if x { 2. } else { -2. };
    let [a, b] = solve(sign(marked[0]), sign(marked[1]), 1);
    assert!(a == 1. && b == 2. / 3.);
}

#[test]
fn oracle() {
    for depth in 1..=12 {
        for left in [2., -2.] {
            for right in [2., -2.] {
                let [a, b] = solve(left, right, depth);
                assert_eq!(a, 1.);
                assert!((0.5 * a + 0.25 * b - (1. - 1. / (1. + 2. * depth as f64))).abs() < 1e-15);
            }
        }
    }
    assert!(!kernel::response(&[0; 8], &[0; 8], 1, &mut [0; 8]));
}
