//! Compile the active edge labels to a fixed in-place state layout.
//! Every independent row has its own exterior assignment. Inputs are
//! copied to registers before any output for that row is written.
use super::{network::offsets, C};
use anyhow::{ensure, Result};
use pulp::{Arch, Simd, WithSimd};
use std::collections::BTreeMap;
use std::rc::Rc;

pub(super) type Pair = [f32; 2];

pub(super) struct Map {
    pub read: Vec<usize>,
    pub write: Vec<usize>,
    pub ext: [usize; 768],
    pub rows: usize,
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
        let mut widths = vec![0u64; 23];
        let mut width = start.len();
        let mut ops = vec![];
        let mut orders = vec![start];
        for a in &axes[1..axes.len() - 1] {
            let (mut inp, out): (Vec<_>, Vec<_>) =
                clean(a).into_iter().partition(|k| active.contains_key(k));
            let ri: Vec<_> = inp.iter().map(|k| active.remove(k).unwrap()).collect();
            let ext: Vec<_> = active.values().copied().collect();
            let mut ro = ri.clone();
            for k in 0..23 {
                if ro.len() >= out.len() {
                    break;
                }
                if !ext.contains(&k) && !ro.contains(&k) {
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
            orders.push(inp);
            ops.push((ri, ro, ext));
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
        for (ri, ro, e) in ops {
            let mut bits = e.iter().copied().map(rank).collect::<Vec<_>>();
            bits.sort_unstable();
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
            });
        }
        let mut indices = vec![];
        let mut base = vec![0];
        for (a, mut order) in axes.iter().zip(orders) {
            order.extend(cut.iter().filter(|k| a.contains(k)));
            ensure!(order.len() == a.len(), "invalid projection");
            let v = offsets(a, &order);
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
    pub fn pack(&self, data: &[Rc<[C]>], buf: &mut [Pair]) {
        for (j, a) in data.iter().enumerate() {
            for (target, &k) in buf[self.base[j]..].iter_mut().zip(&self.index[j]) {
                *target = [a[k].re as f32, a[k].im as f32];
            }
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
                Arch::new().dispatch(Apply {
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
        if m.write.len() >= 4 && m.rows >= lanes && m.ext[lanes - 1] == lanes - 1 {
            match m.read.len() {
                2 => return self.vector::<S, 2>(simd),
                4 => return self.vector::<S, 4>(simd),
                8 => return self.vector::<S, 8>(simd),
                16 => return self.vector::<S, 16>(simd),
                32 => return self.vector::<S, 32>(simd),
                _ => {}
            }
        }
        let mut v = [[0.; 2]; 256];
        for row in 0..m.rows {
            let base = m.base(row);
            for (&k, x) in m.read.iter().zip(&mut v) {
                *x = [self.re[base + k], self.im[base + k]]
            }
            for (col, &k) in m.write.iter().enumerate() {
                let (mut a, mut b) = (0., 0.);
                for (i, &[x, y]) in v[..m.read.len()].iter().enumerate() {
                    let [r, t] = self.c[col * m.read.len() + i];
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
    fn vector<S: Simd, const I: usize>(self, simd: S) {
        let m = self.op;
        let lanes = S::F32_LANES;
        let (re, _) = S::as_mut_simd_f32s(self.re);
        let (im, _) = S::as_mut_simd_f32s(self.im);
        let r: &[usize; I] = m.read.as_slice().try_into().unwrap();
        let zero = simd.splat_f32s(0.);
        for row in 0..m.rows / lanes {
            let base = m.base(row * lanes);
            let mut input = [[zero; 2]; I];
            for i in 0..I {
                let b = (base + r[i]) / lanes;
                input[i] = [re[b], im[b]];
            }
            for (q, group) in m.write.chunks_exact(4).enumerate() {
                let mut dst = [[zero; 2]; 4];
                let coeff = &self.c[q * I * 4..(q + 1) * I * 4];
                for i in 0..I {
                    let [a, b] = input[i];
                    for j in 0..4 {
                        let [u, v] = coeff[j * I + i].map(|x| simd.splat_f32s(x));
                        dst[j][0] =
                            simd.negate_mul_add_f32s(b, v, simd.mul_add_f32s(a, u, dst[j][0]));
                        dst[j][1] = simd.mul_add_f32s(a, v, simd.mul_add_f32s(b, u, dst[j][1]));
                    }
                }
                for j in 0..4 {
                    let b = (base + group[j]) / lanes;
                    [re[b], im[b]] = dst[j];
                }
            }
        }
    }
}
