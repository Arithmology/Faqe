//! Sum Clifford hidden phases as a binary quadratic form. Its radical
//! imposes affine support conditions on the measured bits.
use super::*;
fn ones(x: &U) -> impl Iterator<Item = usize> + '_ {
    x.iter_u64_digits().enumerate().flat_map(|(k, mut w)| {
        std::iter::from_fn(move || {
            if w == 0 {
                return None;
            }
            let b = w.trailing_zeros() as usize;
            w &= w - 1;
            Some(k * 64 + b)
        })
    })
}
fn parity(a: &U, b: &U) -> bool {
    (a & b).count_ones() % 2 != 0
}
fn phase(t: &[Z]) -> Option<Vec<i32>> {
    let mut a = t[0].clone();
    if a.is_zero() {
        return None;
    }
    let rotations = std::array::from_fn::<_, 4, _>(|_| {
        let z = a.clone();
        a = Z::new(-a.im.clone(), a.re.clone());
        z
    });
    let p = t
        .iter()
        .map(|z| rotations.iter().position(|r| r == z).map(|p| p as i32))
        .collect::<Option<Vec<_>>>()?;
    if p.len() == 4 && (p[3] - p[2] - p[1]) % 2 != 0 {
        None
    } else {
        Some(p)
    }
}
pub(super) struct Reduction {
    offset: U,
    basis: Vec<U>,
    scale: U,
    nullity: usize,
    hidden: usize,
    weights: Vec<(Vec<usize>, Vec<U>)>,
    boundary: Vec<(Vec<usize>, Vec<Z>)>,
    selector: Option<(U, bool)>,
    sign: U,
    turn: Z,
}
pub(super) fn reduce(net: &Network) -> Option<Reduction> {
    let mut external = vec![None; net.nv];
    for &(v, q) in &net.outputs {
        external[v] = Some(q)
    }
    let mut defect = None;
    for f in &net.factors {
        if f.axes.iter().any(|&v| external[v].is_none()) && phase(&f.table).is_none() {
            for &v in &f.axes {
                if external[v].is_none() {
                    if defect.is_some() {
                        return None;
                    }
                    defect = Some(v);
                    external[v] = Some(net.n);
                }
            }
        }
    }
    let mut labels = vec![0; net.nv];
    let mut h = 0;
    for i in 0..net.nv {
        if external[i].is_none() {
            labels[i] = h;
            h += 1
        }
    }
    let (mut linear, mut rows, mut cross) = (vec![0i32; h], vec![U::ZERO; h], vec![U::ZERO; h]);
    let (mut adjust, mut scale, mut boundary, mut weights) = (0i32, U::one(), vec![], vec![]);
    for f in &net.factors {
        if let Some(axes) = f
            .axes
            .iter()
            .map(|&v| external[v])
            .collect::<Option<Vec<_>>>()
        {
            if axes.contains(&net.n) {
                boundary.push((axes, f.table.clone()))
            } else {
                let t = f.table.iter().map(norm).collect::<Vec<_>>();
                if t.iter().all(|v| *v == t[0]) {
                    scale *= &t[0]
                } else {
                    weights.push((axes, t))
                }
            }
            continue;
        }
        let p = phase(&f.table)?;
        scale *= norm(&f.table[0]);
        for (i, &v) in f.axes.iter().enumerate() {
            if external[v].is_none() {
                linear[labels[v]] += p[1 << i]
            } else if Some(v) == defect {
                adjust += p[1 << i]
            }
        }
        if p.len() == 4 && (p[3] - p[2] - p[1]) % 4 != 0 {
            let (mut a, mut b) = (f.axes[0], f.axes[1]);
            if external[b].is_some() {
                std::mem::swap(&mut a, &mut b)
            }
            let j = labels[b];
            if let Some(i) = external[a] {
                cross[j] ^= U::one() << i
            } else {
                let i = labels[a];
                rows[i] ^= U::one() << j;
                rows[j] ^= U::one() << i;
            }
        }
    }
    let mut pivots = HashMap::<u64, (U, U)>::new();
    let mut equations = vec![];
    let mut translation = None;
    for i in 0..h + usize::from(defect.is_some()) {
        let mut col = if i < h {
            let mut x = rows[i].clone();
            x.set_bit(i as u64, linear[i] % 2 != 0);
            x
        } else {
            let mut x = U::ZERO;
            for (j, v) in cross.iter().enumerate() {
                x.set_bit(j as u64, v.bit(net.n as u64))
            }
            x
        };
        let mut d = U::one() << i;
        while !col.is_zero() {
            let j = col.bits() - 1;
            if let Some((v, t)) = pivots.get(&j) {
                col ^= v;
                d ^= t
            } else {
                pivots.insert(j, (col.clone(), d.clone()));
                break;
            }
        }
        if !col.is_zero() {
            continue;
        }
        d.set_bit(h as u64, false);
        let (mut q, mut label) = (0i32, U::ZERO);
        for j in ones(&d) {
            q += linear[j] + 2 * (&rows[j] & &d & ((U::one() << j) - 1u32)).count_ones() as i32;
            label ^= &cross[j];
        }
        if i == h {
            label.set_bit(net.n as u64, false);
            translation = Some(label);
            adjust -= q
        } else {
            equations.push((label, (q / 2) & 1 != 0))
        }
    }
    let mut selector = None;
    if defect.is_some() && translation.is_none() {
        let (mut m, b) = equations.iter().find(|(a, _)| a.bit(net.n as u64))?.clone();
        for (a, y) in &mut equations {
            if a.bit(net.n as u64) {
                *a ^= &m;
                *y ^= b
            }
        }
        m.set_bit(net.n as u64, false);
        selector = Some((m, b))
    }
    let nullity = equations.len();
    let mut reduced = BTreeMap::<usize, (U, bool)>::new();
    for (mut mask, mut rhs) in equations {
        while !mask.is_zero() {
            let j = mask.bits() as usize - 1;
            if let Some((v, t)) = reduced.get(&j) {
                mask ^= v;
                rhs ^= *t
            } else {
                reduced.insert(j, (mask, rhs));
                break;
            }
        }
    }
    let solve = |mut v: U, affine: bool| {
        for (&j, (x, y)) in &reduced {
            v.set_bit(j as u64, parity(&v, x) ^ (affine && *y))
        }
        v
    };
    let basis = net
        .outputs
        .iter()
        .filter(|(_, q)| !reduced.contains_key(q))
        .map(|&(_, q)| solve(U::one() << q, false))
        .collect();
    let (a, b) = [(1, 0), (0, 1), (-1, 0), (0, -1)][adjust.rem_euclid(4) as usize];
    Some(Reduction {
        offset: solve(U::ZERO, true),
        basis,
        scale: scale << (h + nullity),
        hidden: h,
        nullity,
        weights,
        boundary,
        selector,
        sign: translation.unwrap_or_default(),
        turn: Z::new(a.into(), b.into()),
    })
}

fn key(x: &U, axes: &[usize]) -> usize {
    axes.iter()
        .enumerate()
        .map(|(i, &q)| usize::from(x.bit(q as u64)) << i)
        .sum()
}
impl Reduction {
    pub(super) fn draw(&self, net: &Network, count: usize, r: &mut Mt) -> Result<(Vec<U>, Value)> {
        let free = self.basis.len();
        let word = |index: &U| ones(index).fold(self.offset.clone(), |x, j| x ^ &self.basis[j]);
        let (words, mut stats) = if free == 0 || self.weights.is_empty() && self.boundary.is_empty()
        {
            (
                (0..count)
                    .map(|_| word(&r.int(free as u32)) ^ &net.fixed)
                    .collect(),
                json!({"calls":0}),
            )
        } else {
            super::draw(net.n, count, free, &net.z, r, |index| {
                let x = word(index);
                let mut value = self.scale.clone();
                for (axes, t) in &self.weights {
                    value *= &t[key(&x, axes)]
                }
                if !self.boundary.is_empty() {
                    let part = |bit: bool| {
                        let mut a = x.clone();
                        a.set_bit(net.n as u64, bit);
                        self.boundary
                            .iter()
                            .fold(Z::one(), |s, (axes, t)| s * &t[key(&a, axes)])
                    };
                    let amp = if let Some((mask, b)) = &self.selector {
                        part(parity(&x, mask) ^ *b)
                    } else {
                        let w = &self.turn * part(true);
                        if parity(&x, &self.sign) {
                            part(false) - w
                        } else {
                            part(false) + w
                        }
                    };
                    value *= norm(&amp)
                }
                (x ^ &net.fixed, value)
            })?
        };
        stats.as_object_mut().unwrap().extend(json!({"method":"phase","hidden":self.hidden,"defect":usize::from(!self.boundary.is_empty()),"free":free,"nullity":self.nullity,"paths":0,"cells":0}).as_object().unwrap().clone());
        Ok((words, stats))
    }
}
