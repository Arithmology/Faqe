#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/faqe/native/kernels/simon.rs"]
mod kernel;

#[cfg(kani)]
#[kani::proof]
fn ordered_support() {
    let period: u32 = kani::any();
    let rank: u32 = kani::any();
    kani::assume(period < 4096 && rank < if period == 0 { 4096 } else { 2048 });
    let word = kernel::word(rank, period);
    assert!(word < 4096 && (period & word).count_ones() % 2 == 0);
    if period == 0 {
        assert!(word == rank);
    } else if rank > 0 {
        assert!(kernel::word(rank - 1, period) < word);
    }
}

#[test]
fn oracle() {
    for mask in 0..256u32 {
        let mut rank = 0;
        for w in 0..256u32 {
            if (mask & w).count_ones() % 2 == 0 {
                assert_eq!(kernel::word(rank, mask), w);
                rank += 1;
            }
        }
    }
}
