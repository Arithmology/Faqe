#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/faqe/native/kernels/spin.rs"]
mod kernel;

#[cfg(kani)]
#[kani::proof]
fn conjugate_pairs() {
    let n: usize = kani::any();
    let j: usize = kani::any();
    kani::assume(j < n);
    if let Some(count) = kernel::modes(n) {
        let representative = if j < count { j } else { n - 1 - j };
        let k = kernel::momentum(representative);
        assert!(count * 2 == n && representative < count);
        assert!(k < n && k % 2 == 1);
        assert!((2 * j + 1 == k) ^ (2 * j + 1 == 2 * n - k));
    } else {
        assert!(n < 2 || n > 256 || n % 2 == 1);
    }
}

#[cfg(test)]
extern crate std;
#[test]
fn oracle() {
    for n in [2, 4, 32, 256] {
        let times = [0., 0.4, 1.2, 15.];
        let mut out = [0.; 4];
        assert!(kernel::simulation(
            n,
            &times,
            &mut out,
            f64::sin_cos,
            f64::sqrt
        ));
        for (t, x) in times.into_iter().zip(out) {
            let mut sum = 0.;
            for j in 0..n {
                let k = (2 * j + 1) as f64 * core::f64::consts::PI / n as f64;
                let a = 2. * (0.2 - k.cos());
                let b = 2. * k.sin();
                let e = a.hypot(b);
                sum += (a * a + b * b * (2. * e * t).cos()) / (e * e);
            }
            assert!((x - sum / n as f64).abs() < 1e-12);
        }
    }
    assert!(kernel::modes(3).is_none());
}
