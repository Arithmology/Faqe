#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/faqe/native/kernels/amplitude_estimation.rs"]
mod kernel;

#[cfg(kani)]
#[kani::proof]
fn each_bin_once() {
    let n: usize = kani::any();
    let x: usize = kani::any();
    kani::assume(n >= 2 && n <= 4096 && n.is_power_of_two() && x < n);
    let k = core::cmp::min(x, n - x);
    let other = kernel::partner(k, n);
    assert!(k <= n / 2);
    assert!((x == k) ^ (other == Some(x)));
    assert!(other.is_none() == (k == 0 || k == n / 2));
}

#[cfg(test)]
extern crate std;
#[test]
fn oracle() {
    // Magnitude squared of a direct complex sum, one tick at a time.
    for n in [2, 4, 8, 16, 32] {
        let phase = 0.371 * n as f64;
        let pi = core::f64::consts::PI;
        let mut expected = [0.; 17];
        for j in 0..n {
            let (mut re, mut im) = (0., 0.);
            for tick in 0..n {
                let (s, c) = (2. * pi * (phase - j as f64) * tick as f64 / n as f64).sin_cos();
                re += c;
                im += s;
            }
            expected[j.min(n - j)] += (re * re + im * im) / (n * n) as f64;
        }
        for k in 0..=n / 2 {
            let value = kernel::mass(k, n, phase, (pi * phase).sin() / n as f64, f64::sin);
            assert!((value - expected[k]).abs() < 1e-12);
        }
    }
}
