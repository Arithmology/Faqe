#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/faqe/native/kernels/maxcut.rs"]
mod kernel;
use kernel::{active, winning_lanes};

// Scalar oracle for a single candidate. Enumerate sufficient sets by number.
fn wins(bad: [u64; 3], winners: u8, lane: usize) -> bool {
    let mut pattern = 0u8;
    for i in 0..3 {
        pattern |= ((bad[i] >> lane) as u8 & 1) << i;
    }
    (1..8).any(|s| winners & (1 << s) != 0 && s & pattern == s)
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(9)]
fn packed_decisions() {
    let remaining: usize = kani::any();
    let lane: usize = kani::any();
    kani::assume(lane < 64);
    let bad = kani::any();
    let winners = kani::any();
    let bit = 1u64 << lane;
    let mask = active(remaining);
    assert!((mask & bit != 0) == (lane < remaining));
    let flips = winning_lanes(bad, winners, mask);
    assert!((flips & bit != 0) == (lane < remaining && wins(bad, winners, lane)));
}

#[test]
fn oracle() {
    // All eight possible local configurations repeated across the batch.
    let bad = [
        0xaaaa_aaaa_aaaa_aaaa,
        0xcccc_cccc_cccc_cccc,
        0xf0f0_f0f0_f0f0_f0f0,
    ];
    for winners in 0..=u8::MAX {
        for remaining in 0..=65 {
            let mut expected = 0;
            for k in 0..remaining.min(64) {
                if wins(bad, winners, k) {
                    expected |= 1u64 << k;
                }
            }
            assert_eq!(winning_lanes(bad, winners, active(remaining)), expected);
        }
    }
}
