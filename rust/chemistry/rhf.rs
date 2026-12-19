//! Restricted Hartree-Fock for isolated N2 along z, in the fixed 6-31G
//! basis of the original offline example. Only Cartesian s and p occur.
use super::{Integrals, N};
use anyhow::{bail, Result};
use nalgebra::{DMatrix as Matrix, DVector};
use std::f64::consts::PI;
const M: usize = 18;

struct Orbital {
    z: f64,
    axis: usize,
    primitives: Vec<(f64, f64)>,
}

fn basis(d: f64) -> Vec<Orbital> {
    let mut basis = vec![];
    for z in [0., d] {
        let mut shell = |axis: usize, coeffs: &[(f64, f64)]| {
            let mut primitives = vec![];
            for &(a, c) in coeffs {
                let normalization =
                    (2. * a / PI).powf(0.75) * if axis < 3 { 2. * a.sqrt() } else { 1. };
                primitives.push((a, c * normalization));
            }
            let mut norm = 0.;
            for &(a, c) in &primitives {
                for &(b, e) in &primitives {
                    norm += c
                        * e
                        * (PI / (a + b)).powf(1.5)
                        * if axis < 3 { 0.5 / (a + b) } else { 1. };
                }
            }
            for (_, c) in &mut primitives {
                *c /= norm.sqrt();
            }
            basis.push(Orbital {
                axis,
                z,
                primitives,
            });
        };
        shell(
            3,
            &[
                (4173.511, 0.0018348),
                (627.4579, 0.013995),
                (142.9021, 0.068587),
                (40.23433, 0.232241),
                (12.82021, 0.46907),
                (4.390437, 0.360455),
            ],
        );
        shell(
            3,
            &[
                (11.626358, -0.114961),
                (2.71628, -0.169118),
                (0.772218, 1.145852),
            ],
        );
        shell(3, &[(0.2120313, 1.)]);
        for i in 0..3 {
            shell(
                i,
                &[
                    (11.626358, 0.06758),
                    (2.71628, 0.323907),
                    (0.772218, 0.740895),
                ],
            )
        }
        for i in 0..3 {
            shell(i, &[(0.2120313, 1.)])
        }
    }
    basis
}

// Hermite expansion coefficients for a product of primitive Gaussians.
fn expand(l: usize, r: usize, x: f64, y: f64, w: f64) -> [f64; 5] {
    let mut e = [1., 0., 0., 0., 0.];
    for i in 0..l + r {
        let mut next = [0.; 5];
        for t in 0..=i {
            next[t] += e[t] * if i < l { x } else { y };
            next[t + 1] += e[t] * w;
            if t > 0 {
                next[t - 1] += e[t] * t as f64;
            }
        }
        e = next;
    }
    e
}
struct Pair {
    p: f64,
    z: f64,
    terms: Vec<([usize; 3], f64)>,
}
fn products(left: &Orbital, right: &Orbital) -> (f64, f64, Vec<Pair>) {
    let (mut s, mut kinetic, mut pairs) = (0., 0., vec![]);
    for &(a, c) in &left.primitives {
        for &(b, d) in &right.primitives {
            let p = a + b;
            let z = (a * left.z + b * right.z) / p;
            let fac = c * d * (-a * b / p * (left.z - right.z).powi(2)).exp();
            let mut terms = vec![([0; 3], fac)];
            let mut norm = [0.; 3];
            let mut lap = [0.; 3];
            for axis in 0..3 {
                let l = usize::from(left.axis == axis);
                let r = usize::from(right.axis == axis);
                let x = if axis == 2 { z - left.z } else { 0. };
                let y = if axis == 2 { z - right.z } else { 0. };
                let e = expand(l, r, x, y, 0.5 / p);
                norm[axis] = e[0];
                lap[axis] =
                    b * (2 * r + 1) as f64 * e[0] - 2. * b * b * expand(l, r + 2, x, y, 0.5 / p)[0];
                let mut next = vec![];
                for (id, v) in terms {
                    for (i, &f) in e[..=l + r].iter().enumerate() {
                        if f != 0. {
                            let mut idx = id;
                            idx[axis] = i;
                            next.push((idx, v * f))
                        }
                    }
                }
                terms = next;
            }
            let prefactor = fac * (PI / p).powf(1.5);
            s += prefactor * norm.iter().product::<f64>();
            for k in 0..3 {
                kinetic += prefactor * lap[k] * norm[(k + 1) % 3] * norm[(k + 2) % 3]
            }
            pairs.push(Pair { p, z, terms });
        }
    }
    (s, kinetic, pairs)
}

// (-2p)^m F_m(p R²), 0 <= m <= 4. Downward recurrence near the origin.
fn boys(p: f64, z: f64) -> [f64; 5] {
    let t = p * z * z;
    let mut f = [0.; 5];
    let exp = (-t).exp();
    if t < 8. {
        let mut term = exp / 9.;
        for i in 0..72 {
            f[4] += term;
            term *= 2. * t / (11 + 2 * i) as f64;
            if term < 1e-18 {
                break;
            }
        }
        for i in (0..4).rev() {
            f[i] = (2. * t * f[i + 1] + exp) / (2 * i + 1) as f64
        }
    } else {
        f[0] = 0.5 * (PI / t).sqrt() * libm::erf(t.sqrt());
        for i in 1..5 {
            f[i] = ((2 * i - 1) as f64 * f[i - 1] - exp) / (2. * t)
        }
    }
    let mut factor = 1.;
    for x in &mut f {
        *x *= factor;
        factor *= -2. * p;
    }
    f
}
fn coulomb(a: &Pair, b: &Pair) -> f64 {
    let z = a.z - b.z;
    let mut aux = None;
    let mut v = 0.;
    for &([i, j, k], x) in &a.terms {
        for &([l, m, n], y) in &b.terms {
            let (u, w) = (i + l, j + m);
            if u % 2 != 0 || w % 2 != 0 {
                continue;
            }
            let f = aux.get_or_insert_with(|| boys(a.p * b.p / (a.p + b.p), z));
            let h = (u + w) / 2;
            let r = match k + n {
                0 => f[h],
                1 => z * f[h + 1],
                2 => f[h + 1] + z * z * f[h + 2],
                3 => 3. * z * f[2] + z.powi(3) * f[3],
                _ => 3. * f[2] + 6. * z * z * f[3] + z.powi(4) * f[4],
            };
            let term = x * y * r * if u == 4 || w == 4 { 3. } else { 1. };
            if (l + m + n) % 2 == 0 {
                v += term
            } else {
                v -= term
            }
        }
    }
    v
}
type Mat = Matrix<f64>;
fn idx(a: usize, b: usize, c: usize, d: usize) -> usize {
    ((a * M + b) * M + c) * M + d
}
fn atomic(d: f64) -> (Mat, Mat, Vec<f64>) {
    let orbitals = basis(d);
    let mut s = Mat::zeros(M, M);
    let mut h = Mat::zeros(M, M);
    let mut v = vec![0.; M.pow(4)];
    let mut pairs = vec![];
    for i in 0..M {
        for j in 0..=i {
            let (overlap, mut energy, ps) = products(&orbitals[i], &orbitals[j]);
            s[(i, j)] = overlap;
            s[(j, i)] = overlap;
            for a in &ps {
                for z in [0., d] {
                    let f = boys(a.p, a.z - z);
                    for &([u, w, k], x) in &a.terms {
                        if u % 2 != 0 || w % 2 != 0 {
                            continue;
                        }
                        let r = match k {
                            0 => f[(u + w) / 2],
                            1 => (a.z - z) * f[1],
                            _ => f[1] + (a.z - z).powi(2) * f[2],
                        };
                        energy -= 14. * PI / a.p * x * r;
                    }
                }
            }
            h[(i, j)] = energy;
            h[(j, i)] = energy;
            pairs.push((i, j, ps));
        }
    }
    for (r, (i, j, left)) in pairs.iter().enumerate() {
        for (k, l, right) in &pairs[..=r] {
            let mut x = 0.;
            for a in left {
                for b in right {
                    x += coulomb(a, b) / (a.p * b.p * (a.p + b.p).sqrt());
                }
            }
            x *= 2. * PI.powf(2.5);
            for (p, q) in [(*i, *j), (*j, *i)] {
                for (a, b) in [(*k, *l), (*l, *k)] {
                    v[idx(p, q, a, b)] = x;
                    v[idx(a, b, p, q)] = x;
                }
            }
        }
    }
    (s, h, v)
}

fn canonical(f: &Mat, x: &Mat) -> Mat {
    // Keep degenerate pi orbitals aligned with the two Cartesian axes.
    let axis = |q: usize| match q % 9 {
        3 | 6 => 0,
        4 | 7 => 1,
        _ => 2,
    };
    let op = x.transpose() * f * x;
    let mut vectors = Mat::zeros(M, M);
    let mut energies = [0.; M];
    for a in 0..3 {
        let ids: Vec<_> = (0..M).filter(|&i| axis(i) == a).collect();
        let eig = op.select_columns(&ids).select_rows(&ids).symmetric_eigen();
        for (i, &p) in ids.iter().enumerate() {
            energies[p] = eig.eigenvalues[i];
            for (j, &q) in ids.iter().enumerate() {
                vectors[(q, p)] = eig.eigenvectors[(j, i)];
            }
        }
    }
    let mut order: Vec<_> = (0..M).collect();
    order.sort_by(|&a, &b| {
        (energies[a] * 1e10)
            .round()
            .total_cmp(&(energies[b] * 1e10).round())
    });
    x * vectors.select_columns(&order)
}
fn fock(h: &Mat, v: &[f64], p: &Mat) -> Mat {
    Mat::from_fn(M, M, |i, j| {
        let mut a = h[(i, j)];
        for k in 0..M {
            for l in 0..M {
                a += p[(k, l)] * (2. * v[idx(i, j, k, l)] - v[idx(i, k, l, j)]);
            }
        }
        a
    })
}
fn scf(s: &Mat, h: &Mat, v: &[f64]) -> Result<Mat> {
    let x = s
        .clone()
        .cholesky()
        .ok_or_else(|| anyhow::anyhow!("singular overlap"))?
        .l()
        .try_inverse()
        .unwrap()
        .transpose();
    let mut p = Mat::zeros(M, M);
    // Initial superposition of atomic 1s, 2s and half filled p shells.
    for a in [0, 9] {
        p[(a, a)] = 1.;
        p[(a + 1, a + 1)] = 1.;
        for q in 3..6 {
            p[(a + q, a + q)] = 0.5
        }
    }
    let mut history = std::collections::VecDeque::new();
    for _ in 0..96 {
        let mut f = fock(h, v, &p);
        let fps = &f * &p * s;
        let err = &fps - fps.transpose();
        if err.norm() < 1e-10 {
            return Ok(canonical(&f, &x));
        }
        if history.len() == 8 {
            history.pop_front();
        }
        history.push_back((f.clone(), err));
        let n = history.len();
        let b = Mat::from_fn(n + 1, n + 1, |i, j| {
            if i == n && j == n {
                0.
            } else if i == n || j == n {
                -1.
            } else {
                history[i].1.dot(&history[j].1)
            }
        });
        let mut rhs = DVector::zeros(n + 1);
        rhs[n] = -1.;
        if let Some(c) = b.lu().solve(&rhs) {
            f.fill(0.);
            for (i, (a, _)) in history.iter().enumerate() {
                f += a * c[i]
            }
        }
        let mo = canonical(&f, &x);
        let occ = mo.columns(0, 7);
        p = occ * occ.transpose();
    }
    bail!("N2 RHF did not converge")
}

pub(super) fn active(bond: f64) -> Result<Integrals> {
    let d = bond / 0.52917721092;
    let (s, h, v) = atomic(d);
    let mut c = scf(&s, &h, &v)?;
    // Degenerate pi orbitals admit arbitrary rotations. Use a fixed diagonal
    // orientation in the virtual subspace to avoid platform-specific choices.
    let occ = c.columns(0, 7);
    let pp = occ * occ.transpose();
    let ff = fock(&h, &v, &pp);
    let eps = (c.transpose() * ff * &c).diagonal();
    for i in 7..M - 1 {
        if (eps[i] - eps[i + 1]).abs() < 1e-8 {
            for j in 0..M {
                let (u, w) = (c[(j, i)], c[(j, i + 1)]);
                c[(j, i)] = (u + w) * std::f64::consts::FRAC_1_SQRT_2;
                c[(j, i + 1)] = (u - w) * std::f64::consts::FRAC_1_SQRT_2;
            }
        }
    }
    let frozen = c.columns(0, 2);
    let p = frozen * frozen.transpose();
    let f = fock(&h, &v, &p);
    let core = 49. / d + p.dot(&(h + &f));
    let active = c.columns(2, N);
    let one = active.transpose() * f * active;
    let mut ints = Integrals {
        core,
        v,
        h: std::array::from_fn(|i| std::array::from_fn(|j| one[(i, j)])),
    };
    // Rotate one leading index at a time, carrying it to the last position.
    let mut width = M.pow(3);
    for _ in 0..4 {
        let mut next = vec![0.; width * N];
        for k in 0..M {
            for (i, &a) in ints.v[k * width..(k + 1) * width].iter().enumerate() {
                for j in 0..N {
                    next[i * N + j] += a * active[(k, j)]
                }
            }
        }
        width = width / M * N;
        ints.v = next;
    }
    Ok(ints)
}
