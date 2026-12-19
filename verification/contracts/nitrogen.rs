#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/faqe/native/kernels/nitrogen.rs"]
mod kernel;

#[cfg(kani)]
#[kani::proof]
fn conserve_particles() {
    let (i, j, a, b): (usize, usize, usize, usize) = kani::any();
    let x = kernel::double(i, j, a, b);
    assert!(x.is_some() == (i < j && j < 5 && a >= 5 && a < b && b < 16));
    if let Some(word) = x {
        assert!(word.count_ones() == 5);
        assert!((word & 31).count_ones() == 3);
        assert!(word & (1 << i | 1 << j) == 0);
        assert!(word & (1 << a | 1 << b) == 1 << a | 1 << b);
    }
}

#[test]
fn oracle() {
    // Equal couplings select larger determinant labels on ties.
    let mut out = [0; 160];
    assert!(kernel::select(&[0.; 16], &[0; 24200], &mut out));
    let mut expected = [0; 160];
    let mut n = 0;
    let mut doubles = 0;
    for w in (0..=u16::MAX).rev() {
        if w.count_ones() == 5
            && ((w & 31).count_ones() >= 4 || ((w & 31).count_ones() == 3 && doubles < 104))
        {
            expected[n] = w;
            n += 1;
            doubles += usize::from((w & 31).count_ones() == 3);
        }
    }
    expected.sort_unstable();
    assert_eq!(n, 160);
    assert_eq!(out, expected);
}
