#![no_std]
#![forbid(unsafe_code)]

#[path = "../../src/faqe/native/kernels/group_testing.rs"]
mod kernel;

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(11)]
fn exactly_the_or_tables() {
    let data: [u8; 8] = kani::any();
    let subset = data[1] as u16 | ((data[2] as u16) << 1) | ((data[4] as u16) << 2);
    let mut valid = subset < 8;
    for i in 0..8 {
        valid &= data[i] == (((i as u16) & subset != 0) as u8);
    }
    let result = kernel::mask(&data);
    assert!(result == if valid { Some(subset) } else { None });
}

#[test]
fn oracle() {
    for m in 0..64u16 {
        let f: [u8; 64] = core::array::from_fn(|i| (m & i as u16 != 0) as u8);
        assert_eq!(kernel::mask(&f), Some(m));
        // Walsh amplitudes by direct signs, squared to integer bin counts.
        let mut start = 0;
        for w in 0..64u16 {
            let mut sum = 0i32;
            for x in 0..64u16 {
                sum += if ((x & w).count_ones() as u8 & 1) == f[x as usize] {
                    1
                } else {
                    -1
                };
            }
            if sum != 0 {
                assert_eq!(kernel::draw(m, start as f64 / 4096.), w);
                start += sum * sum;
            }
        }
        assert_eq!(start, 4096);
    }
    assert_eq!(kernel::mask(&[0, 1, 1, 0]), None);
}
