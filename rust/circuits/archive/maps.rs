//! Compile the active edge labels to a fixed in-place state layout.
//! Every independent row has its own exterior assignment. Inputs are
//! copied to registers before any output for that row is written.
use super::{network::offsets, C};
use anyhow::{ensure, Result};
use pulp::{Arch, Simd, WithSimd};
use std::collections::BTreeMap;

pub(super) type Pair = [f32; 2];

pub(super) struct Map {
    pub read: Vec<usize>,
    pub write: Vec<usize>,
    pub ext: [usize; 768],
    pub rows: usize,
    pub banks: usize,
}

pub(super) struct Layout {
    pub seed: Vec<usize>,
    pub maps: Vec<Map>,
    pub end: Vec<usize>,
    pub slices: usize,
    pub cells: usize,
    index: Vec<Vec<usize>>,
    pub base: Vec<usize>,
}
fn scatter(bits: &[usize]) -> Vec<usize> {
    let mut row = vec![0];
    for bit in bits {
        for j in 0..row.len() {
            row.push(row[j] + (1 << bit))
        }
    }
    row
}
impl Layout {
    pub fn new(axes: &[Vec<usize>], n: usize) -> Result<Self> {
        let cut: &[usize] = if n == 32 { &[458, 413] } else { &[] };
        let clean = |a: &[usize]| {
            a.iter()
                .copied()
                .filter(|x| !cut.contains(x))
                .collect::<Vec<_>>()
        };
        let mut active = BTreeMap::new();
        let start = clean(&axes[0]);
        for (i, &k) in start.iter().enumerate() {
            active.insert(k, i);
        }
        let mut widths = [0u64; 23];
        let mut width = start.len();
        let mut ops = vec![];
        let mut orders = vec![start];
        for a in &axes[1..axes.len() - 1] {
            let (mut inp, mut out): (Vec<_>, Vec<_>) =
                clean(a).into_iter().partition(|k| active.contains_key(k));
            let mut ri: Vec<_> = inp.iter().map(|k| active.remove(k).unwrap()).collect();
            let mut ext: Vec<_> = active.values().copied().collect();
            // One wire tensor of parity gate g copies its outgoing bit
            // to the link (n+3g+2). When these two edges straddle
            // a map it is block diagonal. Keep the bit in place and compile
            // one smaller matrix per value instead of multiplying by zeros.
            let mut held = Vec::new();
            if n == 32 {
                for j in (0..inp.len()).rev() {
                    let a = inp[j];
                    if a < n {
                        continue;
                    }
                    let link = a + 2 - (a - n) % 3;
                    let wire = super::network::copied(n, link);
                    let b = if a == link {
                        wire
                    } else if a == wire {
                        link
                    } else {
                        continue;
                    };
                    if let Some(k) = out.iter().position(|&x| x == b) {
                        active.insert(b, ri.remove(j));
                        held.push((inp.remove(j), out.remove(k), active[&b]));
                    }
                }
            }
            let mut ro = ri.clone();
            for k in 0..23 {
                if ro.len() >= out.len() {
                    break;
                }
                if !ext.contains(&k) && !ro.contains(&k) && !held.iter().any(|t| t.2 == k) {
                    ro.push(k)
                }
            }
            ensure!(ro.len() >= out.len(), "RCS state exceeds 23 active edges");
            ro.truncate(out.len());
            ensure!(
                ri.len().max(ro.len()) <= 8 && ri.len() + ro.len() <= 14,
                "matrix too large"
            );
            for (&k, &slot) in out.iter().zip(&ro) {
                active.insert(k, slot);
            }
            for &slot in ri.iter().chain(ro.iter().skip(ri.len())) {
                widths[slot] += 1 << (ext.len() + ri.len().max(ro.len()));
                width = width.max(slot + 1)
            }
            inp.extend(out);
            let banks = 1usize << held.len();
            for (a, b, slot) in held {
                inp.extend([a, b]);
                ext.push(slot);
            }
            orders.push(inp);
            ops.push((ri, ro, ext, banks));
        }
        let last = clean(axes.last().unwrap());
        ensure!(
            active.len() == last.len() && last.iter().all(|k| active.contains_key(k)),
            "RCS boundary mismatch"
        );
        let end: Vec<_> = last.iter().map(|k| active[k]).collect();
        orders.push(last);
        let mut positions: Vec<_> = (0..width).collect();
        positions.sort_by_key(|&i| widths[i]);
        let rank = |i: usize| positions.iter().position(|&k| k == i).unwrap();
        let index = |v: &[usize]| scatter(&v.iter().copied().map(rank).collect::<Vec<_>>());
        let seed = index(&(0..orders[0].len()).collect::<Vec<_>>());
        let mut maps = vec![];
        for (ri, ro, e, banks) in ops {
            let mut bits = e.iter().copied().map(rank).collect::<Vec<_>>();
            bits[..e.len() - banks.ilog2() as usize].sort_unstable();
            let mut ext = [0; 768];
            for (i, b) in bits.chunks(8).enumerate() {
                let t = scatter(b);
                ext[256 * i..256 * i + t.len()].copy_from_slice(&t);
            }
            maps.push(Map {
                read: index(&ri),
                write: index(&ro),
                ext,
                rows: 1 << e.len(),
                banks,
            });
        }
        let mut indices = vec![];
        let mut base = vec![0];
        for (j, (a, mut order)) in axes.iter().zip(orders).enumerate() {
            order.extend(cut.iter().filter(|k| a.contains(k)));
            ensure!(order.len() == a.len(), "invalid projection");
            let mut v = offsets(a, &order);
            if j > 0 && j <= maps.len() {
                let m = &maps[j - 1];
                let size = m.read.len() * m.write.len();
                if m.banks > 1 {
                    ensure!(
                        m.banks == 2 && v.len() == 4 * size,
                        "unexpected copy projection"
                    );
                    v.drain(size..3 * size);
                }
            }
            base.push(base.last().unwrap() + v.len());
            indices.push(v);
        }
        Ok(Self {
            maps,
            seed,
            end: index(&end),
            slices: 1 << cut.len(),
            cells: 1 << width,
            index: indices,
            base,
        })
    }
    pub fn pack(&self, j: usize, data: &[C], dest: &mut [Pair]) {
        for (target, &k) in dest.iter_mut().zip(&self.index[j]) {
            *target = [data[k].re as f32, data[k].im as f32];
        }
    }
    pub fn lane(&self, i: usize, s: usize) -> usize {
        // Only the hub, penultimate map and last tensor touch the cut labels.
        self.base[i]
            + match i {
                1 => s * self.index[i].len() / self.slices,
                k if k == self.maps.len() => (s >> 1) * (self.index[i].len() / 2),
                k if k == self.maps.len() + 1 => (s & 1) * (self.index[i].len() / 2),
                _ => 0,
            }
    }
    pub fn finish(&self, buf: &[Pair], out: &[Pair]) -> C {
        let mut sum = C::new(0., 0.);
        for (s, slice) in out.chunks(self.end.len()).enumerate() {
            let start = self.lane(self.maps.len() + 1, s);
            for (&[x, y], &[a, b]) in slice.iter().zip(&buf[start..]) {
                sum += C::new(x as f64, y as f64) * C::new(a as f64, b as f64)
            }
        }
        sum
    }
    pub fn cpu(&self, buf: &[Pair], state: &mut [f32], out: &mut [Pair]) -> C {
        let (re, im) = state.split_at_mut(self.cells);
        for s in 0..self.slices {
            for (&i, &a) in self.seed.iter().zip(buf) {
                [re[i], im[i]] = a
            }
            for (j, m) in self.maps.iter().enumerate() {
                m.arch(self.slices).dispatch(Apply {
                    op: m,
                    c: &buf[self.lane(j + 1, s)..],
                    re,
                    im,
                });
            }
            for (&i, v) in self.end.iter().zip(&mut out[s * self.end.len()..]) {
                *v = [re[i], im[i]]
            }
        }
        self.finish(buf, out)
    }
}

impl Map {
    #[inline]
    fn arch(&self, _slices: usize) -> Arch {
        let arch = Arch::new();
        // Keep 256-bit lanes when sixteen rows do not share the same
        // coefficients or the active axes would break a contiguous load.
        #[cfg(target_arch = "x86_64")]
        if matches!(arch, Arch::V4(_))
            && (_slices == 1 || self.ext[15] != 15 || self.rows / self.banks < 16)
        {
            if let Some(v3) = pulp::x86::V3::try_new() {
                return Arch::V3(v3);
            }
        }
        arch
    }
    #[inline(always)]
    fn base(&self, row: usize) -> usize {
        self.ext[row & 255] | self.ext[256 + ((row >> 8) & 255)] | self.ext[512 + (row >> 16)]
    }
}
struct Apply<'a> {
    op: &'a Map,
    c: &'a [Pair],
    re: &'a mut [f32],
    im: &'a mut [f32],
}
impl WithSimd for Apply<'_> {
    type Output = ();
    #[inline(always)]
    fn with_simd<S: Simd>(self, simd: S) {
        let m = self.op;
        let lanes = S::F32_LANES;
        if m.rows / m.banks >= lanes && m.ext[lanes - 1] == lanes - 1 {
            match (m.read.len(), m.write.len()) {
                (2, 2) => return self.vector::<S, 2, 2>(simd),
                (4, 2) => return self.vector::<S, 4, 2>(simd),
                (2, 4..) => return self.vector::<S, 2, 4>(simd),
                (4, 4..) => return self.vector::<S, 4, 4>(simd),
                (8, 4..) => return self.vector::<S, 8, 4>(simd),
                (16, 4..) => return self.vector::<S, 16, 4>(simd),
                (32, 4..) => return self.vector::<S, 32, 4>(simd),
                _ => {}
            }
        }
        // If a matrix consumes low address bits, successive rows cannot
        // share a vector load. Accumulate across output columns instead.
        match (m.read.len(), m.write.len()) {
            (4, 4) => return self.columns::<4, 4>(),
            (8, 8) => return self.columns::<8, 8>(),
            (8, 16) => return self.columns::<8, 16>(),
            (4, 8) => return self.columns::<4, 8>(),
            _ => {}
        }
        let mut v = [[0.; 2]; 256];
        let per = m.rows / m.banks;
        for row in 0..m.rows {
            let start = (row >> per.ilog2()) * m.read.len() * m.write.len();
            let base = m.base(row);
            for (&k, x) in m.read.iter().zip(&mut v) {
                *x = [self.re[base + k], self.im[base + k]]
            }
            for (col, &k) in m.write.iter().enumerate() {
                let (mut a, mut b) = (0., 0.);
                for (i, &[x, y]) in v[..m.read.len()].iter().enumerate() {
                    let [r, t] = self.c[start + col * m.read.len() + i];
                    a += x * r - y * t;
                    b += x * t + y * r;
                }
                self.re[base + k] = a;
                self.im[base + k] = b;
            }
        }
    }
}
impl Apply<'_> {
    #[inline(always)]
    fn columns<const I: usize, const O: usize>(self) {
        let m = self.op;
        let inputs: &[usize; I] = m.read.as_slice().try_into().unwrap();
        let outputs: &[usize; O] = m.write.as_slice().try_into().unwrap();
        let rows = m.rows / m.banks;
        for bank in 0..m.banks {
            let coeff = &self.c[bank * I * O..(bank + 1) * I * O];
            let matrix: [[Pair; O]; I] =
                std::array::from_fn(|i| std::array::from_fn(|j| coeff[j * I + i]));
            for row in bank * rows..(bank + 1) * rows {
                let base = m.base(row);
                let mut dst = [[0f32; 2]; O];
                for i in 0..I {
                    let a = self.re[base + inputs[i]];
                    let b = self.im[base + inputs[i]];
                    for j in 0..O {
                        let [x, y] = matrix[i][j];
                        dst[j][0] += a * x - b * y;
                        dst[j][1] += a * y + b * x;
                    }
                }
                for j in 0..O {
                    let k = base + outputs[j];
                    [self.re[k], self.im[k]] = dst[j];
                }
            }
        }
    }
    #[inline(always)]
    fn vector<S: Simd, const I: usize, const W: usize>(self, simd: S) {
        let m = self.op;
        let lanes = S::F32_LANES;
        let (re, _) = S::as_mut_simd_f32s(self.re);
        let (im, _) = S::as_mut_simd_f32s(self.im);
        let r: &[usize; I] = m.read.as_slice().try_into().unwrap();
        let zero = simd.splat_f32s(0.);
        let per = m.rows / m.banks;
        for row in 0..m.rows / lanes {
            let start = ((row * lanes) >> per.ilog2()) * I * m.write.len();
            let base = m.base(row * lanes);
            let mut input = [[zero; 2]; I];
            for i in 0..I {
                let b = (base + r[i]) / lanes;
                input[i] = [re[b], im[b]];
            }
            for (q, group) in m.write.as_chunks::<W>().0.iter().enumerate() {
                let mut dst = [[zero; 2]; W];
                let coeff = &self.c[start + q * I * W..start + (q + 1) * I * W];
                for i in 0..I {
                    let [a, b] = input[i];
                    for j in 0..W {
                        let [u, v] = coeff[j * I + i].map(|x| simd.splat_f32s(x));
                        dst[j][0] =
                            simd.negate_mul_add_f32s(b, v, simd.mul_add_f32s(a, u, dst[j][0]));
                        dst[j][1] = simd.mul_add_f32s(a, v, simd.mul_add_f32s(b, u, dst[j][1]));
                    }
                }
                for j in 0..W {
                    let b = (base + group[j]) / lanes;
                    [re[b], im[b]] = dst[j];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copied_bits_match_dense_maps_in_either_direction() {
        // Include a reversed ZZ and an incoming link. Low exterior slots
        // exercise adjacent SIMD rows, and a single slot forces short rows.
        for (a, b) in [(32, 34), (34, 32), (276, 277), (277, 276)] {
            for bits in [1, 5] {
                let mut start = vec![a, 0];
                start.extend(3..3 + bits);
                let mut end = vec![b, 2];
                end.extend(3..3 + bits);
                let layout = Layout::new(&[start, vec![0, a, 2, b], end], 32).unwrap();
                let m = &layout.maps[0];
                assert_eq!((m.banks, m.read.len(), m.write.len()), (2, 2, 2));
                let dense: [C; 16] = std::array::from_fn(|k| {
                    if (k >> 1) & 1 == k >> 3 {
                        C::new(k as f64 + 1., -1.)
                    } else {
                        C::default()
                    }
                });
                let mut packed = [[0.; 2]; 8];
                layout.pack(1, &dense, &mut packed);
                let mut re = vec![0.; layout.cells];
                let mut im = vec![0.; layout.cells];
                for (i, &k) in layout.seed.iter().enumerate() {
                    re[k] = (i + 1) as f32;
                }
                m.arch(4).dispatch(Apply {
                    op: m,
                    c: &packed,
                    re: &mut re,
                    im: &mut im,
                });
                for (i, &k) in layout.end.iter().enumerate() {
                    let out = ((i & 1) << 1) | ((i >> 1) & 1);
                    let expected: C = (0..4)
                        .map(|j| {
                            let input = (i & !3) | ((j & 1) << 1) | (j >> 1);
                            dense[out * 4 + j] * (input + 1) as f64
                        })
                        .sum();
                    assert_eq!(C::new(re[k] as f64, im[k] as f64), expected);
                }
            }
        }
    }
}
