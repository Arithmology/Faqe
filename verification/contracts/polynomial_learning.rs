#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/faqe/native/kernels/polynomial_learning.rs"]
mod kernel;

fn direct(input: &[u8], i: usize) -> u8 {
    let mut bit = 0;
    for (j, &v) in input.iter().enumerate() {
        if i & j == j {
            bit ^= v;
        }
    }
    bit
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(12)]
fn all_coefficients() {
    let f: [u8; 8] = kani::any();
    let mut g = f;
    assert!(kernel::transform(&mut g));
    let i: usize = kani::any();
    kani::assume(i < 8);
    assert!(g[i] == direct(&f, i));
}

#[test]
fn oracle() {
    for bits in 0..256 {
        let f: [u8; 8] = core::array::from_fn(|i| ((bits >> i) & 1) as u8);
        let mut g = f;
        assert!(kernel::transform(&mut g));
        for i in 0..8 {
            assert_eq!(g[i], direct(&f, i));
        }
    }
    let mut max = [1; 4096];
    assert!(kernel::transform(&mut max));
    assert_eq!(max[0], 1);
    assert!(max[1..].iter().all(|&x| x == 0));
    assert!(!kernel::transform(&mut [0; 3]));
}
