//! N2 in the 16-orbital, ten-electron active space. All matrix elements use
//! chemist's ordering (pq|rs). Work in the spin-exchange symmetric sector.
use crate::kernels::nitrogen;
use anyhow::{bail, ensure, Result};
use nalgebra::{DMatrix, DVector};
use std::f64::consts::SQRT_2;
mod rhf;
const N: usize = 16;
pub const FRESH: usize = 208;

#[derive(Default)]
struct Integrals {
    core: f64,
    h: [[f64; N]; N],
    v: Vec<f64>,
}
impl Integrals {
    fn eri(&self, i: usize, j: usize, k: usize, l: usize) -> f64 {
        self.v[((i * N + j) * N + k) * N + l]
    }
    fn strings<const K: usize>(&self) -> Result<[u16; K]> {
        let eps = std::array::from_fn::<_, N, _>(|i| {
            self.h[i][i]
                + (0..5)
                    .map(|p| 2. * self.eri(i, i, p, p) - self.eri(i, p, p, i))
                    .sum::<f64>()
        });
        let mut block = Vec::with_capacity(11 * 5 * 11 * 5 * 8);
        for a in 5..N {
            for i in 0..5 {
                for b in 5..N {
                    for j in 0..5 {
                        block.extend(self.eri(a, i, b, j).to_ne_bytes());
                    }
                }
            }
        }
        let mut s = [0; K];
        ensure!(
            nitrogen::select(&eps, &block, &mut s),
            "invalid active space"
        );
        Ok(s)
    }
}

// Reuse the two largest buffers across the entire bond sweep. Separate
// arrays avoid padding every 16-bit column index to an eight-byte boundary.
#[derive(Default)]
pub(crate) struct Workspace {
    columns: Vec<u16>,
    values: Vec<f64>,
}

pub(crate) fn archive(text: &str, work: &mut Workspace) -> Result<f64> {
    let mut ints = Integrals {
        v: vec![0.; N.pow(4)],
        ..Default::default()
    };
    let (meta, data) = text
        .split_once("&END")
        .ok_or_else(|| anyhow::anyhow!("missing header"))?;
    ensure!(meta.contains("NORB=  16,NELEC=10"), "invalid N2 header");
    for line in data.lines().filter(|l| !l.trim().is_empty()) {
        let mut fields = line.split_whitespace();
        let x = fields.next().unwrap().parse::<f64>()?;
        let ids = fields
            .map(str::parse::<usize>)
            .collect::<Result<Vec<_>, _>>()?;
        ensure!(
            x.is_finite() && ids.len() == 4 && ids.iter().all(|&i| i <= N),
            "invalid FCIDUMP row"
        );
        if ids == [0, 0, 0, 0] {
            ints.core = x;
            continue;
        }
        ensure!(ids[0] > 0 && ids[1] > 0, "invalid orbital");
        let (i, j) = (ids[0] - 1, ids[1] - 1);
        if ids[2] == 0 && ids[3] == 0 {
            ints.h[i][j] = x;
            ints.h[j][i] = x;
            continue;
        }
        ensure!(ids[2] > 0 && ids[3] > 0, "invalid pair");
        let (k, l) = (ids[2] - 1, ids[3] - 1);
        for (a, b) in [(i, j), (j, i)] {
            for (c, d) in [(k, l), (l, k)] {
                ints.v[((a * N + b) * N + c) * N + d] = x;
                ints.v[((c * N + d) * N + a) * N + b] = x;
            }
        }
    }
    energy::<160>(&ints, work)
}

pub fn fresh(bond: f64) -> Result<f64> {
    ensure!((0.7..=3.).contains(&bond), "invalid bond length");
    energy::<FRESH>(&rhf::active(bond)?, &mut Workspace::default())
}

fn occupied(s: u16) -> impl Iterator<Item = usize> {
    (0..N).filter(move |&i| s >> i & 1 != 0)
}
fn sign(s: u16, p: usize, q: usize) -> f64 {
    let between = (1u16 << p).wrapping_sub(1) ^ (1u16 << q).wrapping_sub(1);
    if ((s & !(1 << q)) & between).count_ones() % 2 == 0 {
        1.
    } else {
        -1.
    }
}
// One spin's Slater-Condon terms plus the sparse one-body transition table
// shared by both spins. A double excitation costs two fermionic signs.
type Link = (usize, usize, usize, f64);
fn connect<const K: usize>(
    ints: &Integrals,
    s: &[u16; K],
    i: usize,
) -> (Vec<(usize, f64)>, Vec<Link>) {
    let x = s[i];
    let mut same = vec![];
    let mut links = vec![];
    for (j, &y) in s.iter().enumerate() {
        let mut from = occupied(x & !y);
        let mut to = occupied(y & !x);
        let h = match (x ^ y).count_ones() {
            0 => {
                let mut z = 0.;
                for p in occupied(x) {
                    links.push((j, p, p, 1.));
                    z += ints.h[p][p];
                    for q in occupied(x).take_while(|&q| q < p) {
                        z += ints.eri(p, p, q, q) - ints.eri(p, q, q, p);
                    }
                }
                z
            }
            2 => {
                let (p, q) = (to.next().unwrap(), from.next().unwrap());
                let f = sign(x, p, q);
                links.push((j, p, q, f));
                f * (ints.h[p][q]
                    + occupied(x & y)
                        .map(|r| ints.eri(p, q, r, r) - ints.eri(p, r, r, q))
                        .sum::<f64>())
            }
            4 => {
                let (p, q, r, t) = (
                    to.next().unwrap(),
                    from.next().unwrap(),
                    to.next().unwrap(),
                    from.next().unwrap(),
                );
                sign(x, p, q)
                    * sign(x ^ (1 << p) ^ (1 << q), r, t)
                    * (ints.eri(p, q, r, t) - ints.eri(p, t, r, q))
            }
            _ => continue,
        };
        if h.abs() > 1e-13 {
            same.push((j, h))
        }
    }
    (same, links)
}

// Generate only determinant pairs connected to the reference. For each
// unordered pair the normalized basis vector has one or two components.
fn energy<const K: usize>(ints: &Integrals, work: &mut Workspace) -> Result<f64> {
    let s = ints.strings::<K>()?;
    let terms: Vec<_> = (0..K).map(|i| connect(ints, &s, i)).collect();
    let mut pairs = vec![(0, 0)];
    let mut ids = vec![usize::MAX; K * K];
    ids[0] = 0;
    let Workspace { columns, values } = work;
    columns.clear();
    values.clear();
    let mut ends = vec![0usize];
    let mut diag = vec![];
    let mut row = vec![0.; K * K];
    let mut touched = vec![];
    let mut index = 0;
    while index < pairs.len() {
        let (i, j): (usize, usize) = pairs[index];
        let mut add = |p: usize, q: usize, val: f64| {
            if val.abs() < 1e-13 {
                return;
            }
            let key = p.max(q) * K + p.min(q);
            if row[key] == 0. {
                touched.push(key)
            }
            row[key] += val;
        };
        add(i, j, ints.core);
        for &(k, a) in &terms[i].0 {
            add(k, j, a)
        }
        for &(l, a) in &terms[j].0 {
            add(i, l, a)
        }
        for &(k, p, q, f) in &terms[i].1 {
            for &(l, r, t, g) in &terms[j].1 {
                add(k, l, f * g * ints.eri(p, q, r, t))
            }
        }
        diag.push(row[i * K + j]);
        for key in touched.drain(..) {
            let mut value = std::mem::take(&mut row[key]);
            if value.abs() < 1e-12 {
                continue;
            }
            let (k, l) = (key / K, key % K);
            if ids[key] == usize::MAX {
                ids[key] = pairs.len();
                pairs.push((k, l))
            }
            if i == j && k != l {
                value /= SQRT_2
            }
            if i != j && k == l {
                value *= SQRT_2
            }
            columns.push(ids[key] as u16);
            values.push(value);
        }
        index += 1;
        ends.push(values.len());
    }
    let apply = |x: &DVector<f64>| {
        DVector::from_iterator(
            index,
            ends.windows(2).map(|span| {
                columns[span[0]..span[1]]
                    .iter()
                    .zip(&values[span[0]..span[1]])
                    .map(|(&i, &h)| h * x[i as usize])
                    .sum::<f64>()
            }),
        )
    };
    davidson(&diag, apply)
}

// Restart at 22 search vectors. A result requires a small residual in the
// original space, independently of convergence in the projected subspace.
fn davidson(diag: &[f64], apply: impl Fn(&DVector<f64>) -> DVector<f64>) -> Result<f64> {
    let n = diag.len();
    let mut basis: Vec<DVector<f64>> = vec![];
    let mut images = vec![];
    let mut trial = DVector::zeros(n);
    trial[0] = 1.;
    let mut h = DMatrix::zeros(22, 22);
    for _ in 0..180 {
        for _ in 0..2 {
            for v in &basis {
                trial.axpy(-trial.dot(v), v, 1.);
            }
        }
        ensure!(trial.normalize_mut() > 1e-15, "dependent CI correction");
        let image = apply(&trial);
        let m = basis.len();
        basis.push(trial);
        for r in 0..=m {
            h[(m, r)] = basis[r].dot(&image);
            h[(r, m)] = h[(m, r)];
        }
        images.push(image);
        let eig = h
            .view((0, 0), (m + 1, m + 1))
            .into_owned()
            .symmetric_eigen();
        let (k, e) = eig.eigenvalues.argmin();
        let mut x = DVector::zeros(n);
        let mut residual = DVector::zeros(n);
        for i in 0..=m {
            x.axpy(eig.eigenvectors[(i, k)], &basis[i], 1.);
            residual.axpy(eig.eigenvectors[(i, k)], &images[i], 1.);
        }
        residual.axpy(-e, &x, 1.);
        if residual.norm() < 2e-8 {
            return Ok(e);
        }
        if basis.len() == 22 {
            basis.clear();
            images.clear();
            trial = x
        } else {
            for i in 0..n {
                residual[i] /= (diag[i] - e).max(0.01);
            }
            trial = residual;
        }
    }
    bail!("selected CI did not converge")
}
