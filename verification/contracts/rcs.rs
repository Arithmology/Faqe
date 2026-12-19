#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/faqe/native/kernels/rcs.rs"]
mod kernel;

// A full dense shuffle supplies the independent sequence, including the tail.
fn compare<const N: usize>(choices: [usize; N], budget: usize) {
    let mut rows = [0; N];
    let mut dense: [u32; N] = core::array::from_fn(|i| i as u32);
    let (mut used, mut cursor) = (0, 0);
    for front in 0..N {
        let word = if front < budget {
            let pos = choices[front];
            dense.swap(front, pos);
            kernel::choose(&mut rows[..budget], &mut used, front as u32, pos as u32).unwrap()
        } else {
            kernel::suffix(&rows[..used], &mut cursor, front as u32)
        };
        assert!(used <= budget && word == dense[front]);
    }
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(8)]
fn every_prefix() {
    let p: [usize; 4] = kani::any();
    let budget: usize = kani::any();
    kani::assume(budget <= 4);
    for i in 0..4 {
        kani::assume(p[i] >= i && p[i] < 4);
    }
    compare(p, budget);
}

#[test]
fn oracle() {
    for mut code in 0..5040 {
        let p: [usize; 7] = core::array::from_fn(|i| {
            let pos = i + code % (7 - i);
            code /= 7 - i;
            pos
        });
        for budget in 0..=7 {
            compare(p, budget);
        }
    }
    let mut rows = [0; 1];
    let mut used = 0;
    assert_eq!(
        kernel::choose(&mut rows, &mut used, 0, u32::MAX),
        Some(u32::MAX)
    );
    assert_eq!(kernel::suffix(&rows, &mut 0, u32::MAX), 0);
}
