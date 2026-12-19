//! Reproduce 0.2.4 seed semantics. NumPy uses PCG64 with SeedSequence,
//! while circuit sampling uses the integer-seeded MT19937 stream.
use num::BigUint;

pub struct Pcg {
    state: u128,
    inc: u128,
    high: Option<u32>,
}
impl Pcg {
    pub fn new(seed: u64) -> Self {
        fn mix(x: u32, h: &mut u32, m: u32) -> u32 {
            let a = x ^ *h;
            *h = h.wrapping_mul(m);
            let b = a.wrapping_mul(*h);
            b ^ (b >> 16)
        }
        let mut h = 0x43b0d7e5;
        let mut pool = [seed as u32, (seed >> 32) as u32, 0, 0].map(|x| mix(x, &mut h, 0x931e8875));
        for i in 0..4 {
            for j in 0..4 {
                if j != i {
                    let y = 0xca01f9ddu32
                        .wrapping_mul(pool[j])
                        .wrapping_sub(0x4973f715u32.wrapping_mul(mix(pool[i], &mut h, 0x931e8875)));
                    pool[j] = y ^ (y >> 16)
                }
            }
        }
        h = 0x8b51f9dd;
        let mut half = || {
            let w = pool.map(|v| mix(v, &mut h, 0x58f38ded) as u128);
            w[0] << 64 | w[1] << 96 | w[2] | w[3] << 32
        };
        let init = half();
        let inc = half() << 1 | 1;
        let mut r = Self {
            state: inc.wrapping_add(init),
            inc,
            high: None,
        };
        r.next();
        r
    }
    fn next(&mut self) -> u64 {
        self.state = self
            .state
            .wrapping_mul(0x2360ed051fc65da44385df649fccf645)
            .wrapping_add(self.inc);
        ((self.state >> 64) as u64 ^ self.state as u64).rotate_right((self.state >> 122) as u32)
    }
    pub fn uniform(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn pool(&mut self, n: usize) -> usize {
        let x = self.high.take().unwrap_or_else(|| {
            let v = self.next();
            self.high = Some((v >> 32) as u32);
            v as u32
        });
        (x >> (32 - n.ilog2())) as usize
    }
}
pub struct Mt {
    state: [u32; 624],
    at: usize,
}
impl Mt {
    pub fn new(seed: u128) -> Self {
        let mut state = [0u32; 624];
        state[0] = 19650218;
        for i in 1..624 {
            let a = state[i - 1];
            state[i] = 1812433253u32
                .wrapping_mul(a ^ (a >> 30))
                .wrapping_add(i as u32)
        }
        let len = (128 - seed.leading_zeros()).max(1).div_ceil(32);
        let mut i = 1;
        for round in 0..2 {
            for k in 0..624 - round {
                let a = state[i - 1];
                let j = k % len;
                state[i] = if round == 0 {
                    (state[i] ^ 1664525u32.wrapping_mul(a ^ (a >> 30)))
                        .wrapping_add((seed >> (32 * j)) as u32)
                        .wrapping_add(j)
                } else {
                    (state[i] ^ 1566083941u32.wrapping_mul(a ^ (a >> 30))).wrapping_sub(i as u32)
                };
                i += 1;
                if i == 624 {
                    state[0] = state[623];
                    i = 1
                }
            }
        }
        state[0] = 1 << 31;
        Self { state, at: 624 }
    }
    fn next(&mut self) -> u32 {
        if self.at == 624 {
            for i in 0..624 {
                let x = (self.state[i] & 0x80000000) | (self.state[(i + 1) % 624] & 0x7fffffff);
                self.state[i] = self.state[(i + 397) % 624]
                    ^ (x >> 1)
                    ^ if x & 1 != 0 { 0x9908b0df } else { 0 };
            }
            self.at = 0;
        }
        let mut y = self.state[self.at];
        self.at += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c5680;
        y ^= (y << 15) & 0xefc60000;
        y ^ (y >> 18)
    }
    pub fn bits(&mut self, n: u32) -> u32 {
        if n == 0 {
            0
        } else {
            self.next() >> (32 - n)
        }
    }
    pub fn roll(&mut self) -> u64 {
        (self.bits(27) as u64) << 26 | self.bits(26) as u64
    }
    pub fn int(&mut self, n: u32) -> BigUint {
        let mut digits = Vec::with_capacity(n.div_ceil(32) as usize);
        for i in (0..n).step_by(32) {
            digits.push(self.bits((n - i).min(32)))
        }
        BigUint::new(digits)
    }
    pub fn range(&mut self, max: &BigUint) -> BigUint {
        debug_assert!(max.bits() != 0);
        loop {
            let r = self.int(max.bits() as u32);
            if r < *max {
                return r;
            }
        }
    }
    pub fn small(&mut self, max: usize) -> usize {
        loop {
            let r = self.bits(usize::BITS - max.leading_zeros()) as usize;
            if r < max {
                return r;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn streams() {
        let mut r = super::Pcg::new(8);
        assert_eq!(r.next(), 6031573905740948468);
        assert_eq!(super::Pcg::new(u64::MAX).next(), 12544278110101001871);
        assert_eq!(super::Mt::new(42).bits(32), 2746317213);
    }
}
