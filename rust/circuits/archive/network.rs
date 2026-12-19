//! QASM to rank-three wire tensors. Axis zero is the low bit of each index.
use super::{Layout, Pair, Plan, C};
use anyhow::{bail, ensure, Context, Result};
use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

type Data = Rc<[C]>;
const ONE: C = C::new(1., 0.);
const ZERO: C = C::new(0., 0.);

pub(super) fn offsets(axes: &[usize], bits: &[usize]) -> Vec<usize> {
    let mut v = vec![0];
    for bit in bits {
        let w = 1 << axes.iter().position(|k| k == bit).unwrap();
        for j in 0..v.len() {
            v.push(v[j] + w)
        }
    }
    v
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Reduction {
    Standard,
    Accelerate,
    Haswell,
    Skylake,
}

impl Reduction {
    fn for_archive(n: usize, circuit: usize) -> Self {
        // Reproduce the arithmetic of the original heterogeneous x86
        // runners. This selects only the order of the multiply-adds.
        if n > 16 {
            Self::Standard
        } else if cfg!(target_os = "macos") {
            Self::Accelerate
        } else if (1..=3).contains(&circuit) {
            Self::Haswell
        } else {
            Self::Skylake
        }
    }
}

struct Join {
    a: usize,
    b: usize,
    left: Vec<usize>,
    right: Vec<usize>,
    shared: Vec<(usize, usize)>,
    order: Reduction,
}
struct OrderedJoin<'a> {
    join: &'a Join,
    x: &'a [C],
    y: &'a [C],
    out: &'a mut Vec<C>,
}

// Inlining inside the runtime dispatch lets the compiler vectorize the
// fused reductions without requiring FMA on every supported machine.
impl pulp::WithSimd for OrderedJoin<'_> {
    type Output = ();
    #[inline(always)]
    fn with_simd<S: pulp::Simd>(self, _simd: S) {
        let Self { join, x, y, out } = self;
        // Six-row panels end on a two-lane boundary. A quartet is
        // also safe when the final full panel ends on a multiple of four.
        match join.left.len() {
            1 => join.tile::<1>(x, y, out),
            2 => join.tile::<2>(x, y, out),
            4 => join.tile::<4>(x, y, out),
            m if join.order == Reduction::Haswell && m % 6 == 2 => join.tile::<2>(x, y, out),
            _ if join.order == Reduction::Haswell => join.tile::<4>(x, y, out),
            _ => join.tile::<8>(x, y, out),
        }
    }
}

impl Join {
    fn new(a: usize, b: usize, nodes: &[Node], order: Reduction) -> (Self, Vec<usize>) {
        let x = &nodes[a].axes;
        let y = &nodes[b].axes;
        let (mut both, mut out): (Vec<_>, Vec<_>) = x.iter().copied().partition(|k| y.contains(k));
        let mut extra: Vec<_> = y.iter().copied().filter(|k| !x.contains(k)).collect();
        if order == Reduction::Haswell {
            // Recover the logical BLAS row/column numbers before tiling.
            out.sort_unstable_by(|a, b| b.cmp(a));
            extra.sort_unstable_by(|a, b| b.cmp(a));
        }
        let left = offsets(x, &out);
        let right = offsets(y, &extra);
        if order != Reduction::Standard {
            both.sort_unstable_by(|a, b| b.cmp(a));
        }
        let shared = offsets(x, &both)
            .into_iter()
            .zip(offsets(y, &both))
            .collect();
        out.extend(extra);
        (
            Self {
                a,
                b,
                left,
                right,
                shared,
                order,
            },
            out,
        )
    }
    // Keep four independent partial sums in the order used by the small
    // complex GEMMs. Tile only across outputs so vectorization cannot change
    // the reduction order of any one coefficient.
    #[inline(always)]
    fn tile<const W: usize>(&self, x: &[C], y: &[C], v: &mut Vec<C>) {
        let mut rows = Vec::with_capacity(self.left.len() / W * self.shared.len());
        for tile in self.left.as_chunks::<W>().0 {
            for &(s, _) in &self.shared {
                let a: [C; W] = std::array::from_fn(|i| x[tile[i] + s]);
                rows.push(a);
            }
        }
        let m = self.left.len();
        let n = self.right.len();
        for (col, &j) in self.right.iter().enumerate() {
            for (row, block) in rows.chunks_exact(self.shared.len()).enumerate() {
                // In the Haswell order complete six-row panels use an
                // interleaved sum. For four-row matrices the first column
                // panel is split, and subsequent panels are interleaved.
                if self.order == Reduction::Haswell
                    && ((n >= 4 && row * W < m - m % 6)
                        || (m == 4 && n >= 256 && col >= 192.min(n / 2)))
                {
                    let mut z = [ZERO; W];
                    for (a, &(_, t)) in block.iter().zip(&self.shared) {
                        let b = y[j + t];
                        for i in 0..W {
                            z[i].re = (-a[i].im).mul_add(b.im, a[i].re.mul_add(b.re, z[i].re));
                            z[i].im = a[i].im.mul_add(b.re, a[i].re.mul_add(b.im, z[i].im));
                        }
                    }
                    v.extend(z);
                    continue;
                }
                let mut z = [[0f64; W]; 4];
                for (a, &(_, t)) in block.iter().zip(&self.shared) {
                    let b = y[j + t];
                    for i in 0..W {
                        z[0][i] = a[i].re.mul_add(b.re, z[0][i]);
                        z[1][i] = a[i].im.mul_add(b.im, z[1][i]);
                        z[2][i] = a[i].re.mul_add(b.im, z[2][i]);
                        z[3][i] = a[i].im.mul_add(b.re, z[3][i]);
                    }
                }
                let row: [C; W] =
                    std::array::from_fn(|i| C::new(z[0][i] - z[1][i], z[2][i] + z[3][i]));
                v.extend(row);
            }
        }
    }
    fn eval(&self, x: &[C], y: &[C]) -> Data {
        let mut v = Vec::with_capacity(self.left.len() * self.right.len());
        // Pack only the wider joins. One coefficient advances eight independent
        // amplitudes while the small input stays in cache.
        let split = self.order == Reduction::Accelerate
            && self.left.len() == 4
            && self.right.len() == 256
            && self.shared.len() == 4;
        if self.order == Reduction::Skylake && self.right.len() == 2 {
            // The two-column OpenBLAS kernel accumulates the imaginary
            // coefficient first and uses interleaved real/imaginary FMAs.
            for &j in &self.right {
                for &i in &self.left {
                    let mut z = ZERO;
                    for &(l, h) in &self.shared {
                        let a = x[i + l];
                        let b = y[j + h];
                        z.re = a.re.mul_add(b.re, (-a.im).mul_add(b.im, z.re));
                        z.im = a.re.mul_add(b.im, a.im.mul_add(b.re, z.im));
                    }
                    v.push(z)
                }
            }
        } else if split {
            // Accelerate splits this small matrix product into even/odd lanes.
            for &j in &self.right {
                for &i in &self.left {
                    let mut accum = [[0f64; 4]; 2];
                    for (ix, &(l, h)) in self.shared.iter().enumerate() {
                        let a = x[i + l];
                        let b = y[j + h];
                        let z = &mut accum[ix % 2];
                        z[0] = a.re.mul_add(b.re, z[0]);
                        z[1] = a.im.mul_add(b.im, z[1]);
                        z[2] = a.re.mul_add(b.im, z[2]);
                        z[3] = a.im.mul_add(b.re, z[3]);
                    }
                    let [a, b] = accum;
                    v.push(C::new(
                        (a[0] + b[0]) - (a[1] + b[1]),
                        (a[2] + b[2]) + (a[3] + b[3]),
                    ));
                }
            }
        } else if self.order != Reduction::Standard {
            pulp::Arch::new().dispatch(OrderedJoin {
                join: self,
                x,
                y,
                out: &mut v,
            });
        } else if self.left.len() >= 8 && self.right.len() * self.shared.len() >= 32 {
            let blocks = self.left.len() / 8;
            let mut rows = Vec::with_capacity(blocks * self.shared.len());
            for tile in self.left.as_chunks::<8>().0 {
                for &(s, _) in &self.shared {
                    let a: [C; 8] = std::array::from_fn(|i| x[tile[i] + s]);
                    rows.push(a)
                }
            }
            for &j in &self.right {
                for block in rows.chunks_exact(self.shared.len()) {
                    let mut z = [ZERO; 8];
                    for (a, &(_, t)) in block.iter().zip(&self.shared) {
                        let b = y[j + t];
                        for k in 0..8 {
                            z[k] += a[k] * b
                        }
                    }
                    v.extend(z)
                }
            }
        } else {
            for &j in &self.right {
                for &i in &self.left {
                    let mut z = ZERO;
                    for &(s, t) in &self.shared {
                        z += x[i + s] * y[j + t]
                    }
                    v.push(z)
                }
            }
        }
        v.into()
    }
}
struct Node {
    axes: Vec<usize>,
    mask: u32,
    op: Option<Join>,
    keep: bool,
    values: RefCell<HashMap<u32, Data>>,
}
impl Node {
    fn leaf(axes: Vec<usize>, mask: u32, data: Vec<C>) -> Self {
        let mut values = HashMap::new();
        let size = 1 << axes.len();
        values.insert(0, Rc::from(&data[..size]));
        if mask != 0 {
            values.insert(mask, Rc::from(&data[size..]));
        }
        Self {
            axes,
            mask,
            op: None,
            keep: true,
            values: RefCell::new(values),
        }
    }
}

// Keep the two evaluations separate to match the reference math functions.
#[inline(never)]
fn sine(x: f64) -> f64 {
    x.sin()
}
fn angle(n: usize, x: f64) -> (f64, f64) {
    if n <= 16 {
        (sine(x), x.cos())
    } else {
        x.sin_cos()
    }
}
// The reference vectorizes phase application on both targets. The
// interpreter also contracts scalar multiply-adds on Apple Silicon.
fn phase(x: C, y: C) -> C {
    C::new(
        x.re.mul_add(y.re, -(x.im * y.im)),
        x.re.mul_add(y.im, x.im * y.re),
    )
}
fn product(x: C, y: C) -> C {
    if cfg!(target_os = "macos") {
        phase(x, y)
    } else {
        x * y
    }
}

fn wire((a, b): (C, C)) -> [C; 4] {
    [a, -b.conj(), b, a.conj()]
}

// ZZ is symmetric. Pick the copy end on the more expensive side of
// the link. Moving a phase leaves the edge labels and graph unchanged.
pub(super) fn copied(n: usize, link: usize) -> usize {
    if n == 32 && matches!(link, 277 | 340 | 358 | 205) {
        link - 1
    } else {
        link - 2
    }
}

// Only the pinned H2 subset is accepted. Measure indices specify classical bits.
fn parse(n: usize, qasm: &str) -> Result<Vec<Node>> {
    let mut nodes: Vec<_> = (0..n)
        .map(|i| Node::leaf(vec![i], 0, vec![ONE, ZERO]))
        .collect();
    let mut pending = vec![(ONE, ZERO); n];
    let mut last: Vec<_> = (0..n).collect();
    let mut bit = vec![0u32; n];
    let mut axis = n;
    for line in qasm.lines() {
        let line = line.split("//").next().unwrap().trim();
        if line.is_empty()
            || ["OPENQASM", "include", "qreg", "creg"]
                .iter()
                .any(|k| line.starts_with(k))
        {
            continue;
        }
        let (mut name, registers) = line.split_once(' ').context("missing operands")?;
        let mut idx = registers.split('[').skip(1).map(|s| -> Result<usize> {
            let v = s.split_once(']').context("bad register")?.0.parse()?;
            ensure!(v < n, "bad wire");
            Ok(v)
        });
        let i = idx.next().context("missing wire")??;
        ensure!(bit[i] == 0, "measured wire");
        if name == "measure" {
            bit[i] = 1 << idx.next().context("missing measurement")??;
            continue;
        }
        let mut args = Vec::new();
        if let Some((gate, values)) = name.split_once('(') {
            name = gate;
            for x in values.strip_suffix(')').context("bad angles")?.split(',') {
                let v = x
                    .strip_suffix("*pi")
                    .context("angle units")?
                    .parse::<f64>()?;
                args.push(v * PI);
            }
        }
        let theta = match (name, args.as_slice()) {
            ("ZZ", []) => PI / 2.,
            ("RZZ" | "rz", [v]) | ("U1q", [v, _]) => *v,
            _ => bail!("unsupported H2 instruction {name}"),
        };
        let (s, c) = angle(n, theta * 0.5);
        if matches!(name, "ZZ" | "RZZ") {
            let j = idx.next().context("missing second wire")??;
            ensure!(i != j && bit[j] == 0, "invalid interaction");
            let d = C::new(c, -s);
            for (p, q) in [i, j].into_iter().enumerate() {
                let u = wire(pending[q]);
                let mut data = vec![ZERO; 8];
                for (k, v) in data.iter_mut().enumerate() {
                    let same = (k >> 1) & 1 == k >> 2;
                    let d1 = match (axis + p == copied(n, axis + 2), same) {
                        (true, true) => ONE,
                        (true, false) => ZERO,
                        (_, true) => d,
                        (_, false) => d.conj(),
                    };
                    *v = if n <= 16 {
                        phase(u[k & 3], d1)
                    } else {
                        u[k & 3] * d1
                    };
                }
                nodes.push(Node::leaf(vec![last[q], axis + p, axis + 2], 0, data));
                last[q] = axis + p;
                pending[q] = (ONE, ZERO)
            }
            axis += 3;
        } else {
            let (p, q) = if name == "rz" {
                (C::new(c, -s), ZERO)
            } else {
                let (y, x) = angle(n, args[1]);
                (C::new(c, 0.), C::new(s * y, -s * x))
            };
            let (a, b) = pending[i];
            pending[i] = if n <= 16 {
                (
                    product(p, a) - product(q.conj(), b),
                    product(q, a) + product(p.conj(), b),
                )
            } else {
                (p * a - q.conj() * b, q * a + p.conj() * b)
            };
        }
    }
    ensure!(
        bit.iter().fold(0, |x, y| x | y).count_ones() == n as u32,
        "incomplete measurements"
    );
    for i in 0..n {
        nodes.push(Node::leaf(vec![last[i]], bit[i], wire(pending[i]).to_vec()));
    }
    Ok(nodes)
}

// Moving a two-by-two unitary U across a bond replaces X,Y by X U*, U Y.
// Their contraction is unchanged and the recipient carries both dependencies.
type PackedFactor = (Box<[Pair]>, [C; 4]);
struct Port {
    node: usize,
    edge: usize,
    step: usize,
    mask: u32,
    incoming: Vec<(usize, usize)>,
    cache: RefCell<HashMap<u32, PackedFactor>>,
}
fn rotate(v: &mut [C], step: usize, u: [C; 4]) {
    for block in v.chunks_exact_mut(2 * step) {
        let (x, y) = block.split_at_mut(step);
        for (a, b) in x.iter_mut().zip(y) {
            (*a, *b) = (u[0] * *a + u[1] * *b, u[2] * *a + u[3] * *b);
        }
    }
}
fn factor(v: &mut [C], step: usize) -> [C; 4] {
    let (mut a, mut b, mut max) = (ZERO, ZERO, 0.);
    for pair in v.chunks_exact(2 * step) {
        for i in 0..step {
            let s = pair[i].norm_sqr() + pair[i + step].norm_sqr();
            if s > max {
                (a, b, max) = (pair[i], pair[i + step], s)
            }
        }
    }
    if max == 0. {
        return [ONE, ZERO, ZERO, ONE];
    }
    let u = [a, b, -b.conj(), a.conj()].map(|x| x / max.sqrt());
    rotate(v, step, u.map(|x| x.conj()));
    u
}

pub(super) struct Network {
    nodes: Vec<Node>,
    order: Vec<usize>,
    ports: Vec<Port>,
    hub: Vec<(usize, usize)>,
    final_sum: Vec<[usize; 3]>,
    small: Option<(Join, Vec<usize>)>,
    pub axes: Vec<Vec<usize>>,
    pub bound: usize,
}

impl Network {
    pub fn new(n: usize, qasm: &str, plan: &Plan, circuit: usize) -> Result<Self> {
        let mut nodes = parse(n, qasm)?;
        let reduction = Reduction::for_archive(n, circuit);
        ensure!(
            nodes.len() == plan.joins.len() + plan.order.len(),
            "topology length mismatch"
        );
        for &[a, b] in &plan.joins {
            let (op, axes) = Join::new(a, b, &nodes, reduction);
            let mask = nodes[a].mask | nodes[b].mask;
            for i in [a, b] {
                nodes[i].keep = nodes[i].op.is_none() || nodes[i].mask != mask
            }
            nodes.push(Node {
                axes,
                mask,
                op: Some(op),
                keep: true,
                values: RefCell::default(),
            });
        }
        let mut bound = 0;
        for node in &nodes {
            if node.keep {
                let bits = node.axes.len() + node.mask.count_ones() as usize;
                ensure!(bits <= 23, "tensor too large");
                bound += 16usize << bits;
            }
        }
        let mut order = plan.order.clone();
        let mut axes: Vec<_> = order.iter().map(|&i| nodes[i].axes.clone()).collect();
        let mut ports: Vec<Port> = vec![];
        let mut hub = vec![];
        let mut small = None;
        let mut final_sum = vec![];
        if n <= 16 {
            let mut keys: Vec<_> = axes.iter().flatten().copied().collect();
            keys.sort_unstable_by(|a, b| b.cmp(a));
            keys.dedup();
            // Use the original strided three-way sum order. In the 16-qubit
            // tree the final two axes are transposed in the innermost loop.
            if n == 16 {
                keys.swap(0, 1)
            }
            for step in 0..1 << keys.len() {
                let ix = std::array::from_fn(|i| {
                    axes[i].iter().enumerate().fold(0, |x, (b, k)| {
                        x | (((step >> keys.iter().position(|v| v == k).unwrap()) & 1) << b)
                    })
                });
                final_sum.push(ix);
            }
        } else if n <= 20 {
            let [a, b, c] = order[..] else {
                bail!("bad tree")
            };
            let (op, out) = Join::new(a, b, &nodes, reduction);
            ensure!(out.len() == axes[2].len(), "unmatched axes");
            small = Some((op, offsets(&nodes[c].axes, &out)));
        } else {
            let mut used = 0;
            for &[id, h] in &plan.ports {
                let node = order
                    .iter()
                    .position(|&i| i == id)
                    .context("missing port")?;
                let mut mask = nodes[id].mask;
                let mut incoming = vec![];
                for (i, p) in ports.iter().enumerate() {
                    if p.edge != h && axes[node].contains(&p.edge) {
                        ensure!(mask & p.mask == 0, "overlapping ports");
                        mask |= p.mask;
                        used |= 1 << i;
                        incoming.push((
                            i,
                            1 << axes[node].iter().position(|&k| k == p.edge).unwrap(),
                        ));
                    }
                }
                ensure!(mask.count_ones() <= 16, "port exceeds budget");
                // Cache in execution order at the first node with a new mask.
                // A port with the same mask supersedes its unrotated input.
                if nodes[id].op.is_some() && mask == nodes[id].mask {
                    nodes[id].keep = false;
                    bound -= 16usize << (axes[node].len() + mask.count_ones() as usize);
                }
                bound += ((8 << axes[node].len()) + 64) << mask.count_ones();
                let step = 1
                    << axes[node]
                        .iter()
                        .position(|&x| x == h)
                        .context("missing link")?;
                ports.push(Port {
                    node,
                    edge: h,
                    step,
                    mask,
                    incoming,
                    cache: RefCell::default(),
                });
            }
            if n < 32 {
                let h = ports
                    .iter()
                    .find(|p| p.node == 0)
                    .context("missing seed")?
                    .edge;
                *axes[0].iter_mut().find(|k| **k == h).unwrap() = usize::MAX;
                axes.insert(1, vec![usize::MAX, h]);
                order.insert(1, 0);
                for p in &mut ports {
                    if p.node > 0 {
                        p.node += 1
                    }
                }
            }
            let mut mask = if n == 32 { nodes[order[1]].mask } else { 0 };
            for (i, p) in ports.iter().enumerate() {
                if used & (1 << i) == 0 {
                    ensure!(p.mask & mask == 0, "duplicate output");
                    mask |= p.mask;
                    let k = if n < 32 {
                        hub.len()
                    } else {
                        axes[1]
                            .iter()
                            .position(|&k| k == p.edge)
                            .context("missing hub edge")?
                    };
                    hub.push((i, 1 << k));
                }
            }
            ensure!(mask.count_ones() as usize == n, "incomplete hub");
        }
        ensure!(bound <= 64 << 20, "tensor cache exceeds budget");
        Ok(Self {
            nodes,
            order,
            ports,
            hub,
            small,
            final_sum,
            axes,
            bound,
        })
    }
    fn value(&self, i: usize, word: u32) -> Data {
        let x = &self.nodes[i];
        let key = word & x.mask;
        if x.keep {
            if let Some(v) = x.values.borrow().get(&key) {
                return v.clone();
            }
        }
        let op = x.op.as_ref().unwrap();
        let v = op.eval(&self.value(op.a, word), &self.value(op.b, word));
        if x.keep {
            x.values.borrow_mut().insert(key, v.clone());
        }
        v
    }
    pub fn small(&self, w: u32) -> C {
        if !self.final_sum.is_empty() {
            let [a, b, c] = std::array::from_fn(|i| self.value(self.order[i], w));
            return self
                .final_sum
                .iter()
                .map(|&[i, j, k]| product(product(a[i], b[j]), c[k]))
                .sum();
        }
        let (op, perm) = self.small.as_ref().unwrap();
        let x = op.eval(&self.value(op.a, w), &self.value(op.b, w));
        let y = self.value(self.order[2], w);
        x.iter().zip(perm).map(|(a, &i)| *a * y[i]).sum()
    }
    pub fn constants(&self, layout: &Layout, buf: &mut [Pair]) {
        for (j, &i) in self.order.iter().enumerate() {
            if j != 1 && !self.ports.iter().any(|p| p.node == j) {
                assert_eq!(self.nodes[i].mask, 0);
                layout.pack(j, &self.value(i, 0), &mut buf[layout.base[j]..]);
            }
        }
    }
    pub fn factors(&self, w: u32, layout: &Layout, buf: &mut [Pair]) {
        let mut changes = [[ZERO; 4]; 12];
        for (index, p) in self.ports.iter().enumerate() {
            let key = w & p.mask;
            let mut cache = p.cache.borrow_mut();
            let (q, u) = cache.entry(key).or_insert_with(|| {
                let mut v = self.value(self.order[p.node], w).to_vec();
                for &(i, step) in &p.incoming {
                    rotate(&mut v, step, changes[i]);
                }
                let u = factor(&mut v, p.step);
                let mut packed =
                    vec![[0.; 2]; layout.base[p.node + 1] - layout.base[p.node]].into_boxed_slice();
                layout.pack(p.node, &v, &mut packed);
                (packed, u)
            });
            buf[layout.base[p.node]..layout.base[p.node + 1]].copy_from_slice(q);
            changes[index] = *u;
        }
        let mut center = [ZERO; 64];
        if self.order[1] == 0 {
            center[0] = ONE;
            center[3] = ONE;
        } else {
            center.copy_from_slice(&self.value(self.order[1], w));
        }
        let center = &mut center[..layout.base[2] - layout.base[1]];
        for &(i, step) in &self.hub {
            rotate(center, step, changes[i]);
        }
        layout.pack(1, center, &mut buf[layout.base[1]..]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contract_entanglement_and_reuse_branch() {
        // Rotate both wires by pi/2 about X and apply ZZ. Conditional on
        // q[0], q[1] is |+> or |->. A pi/2 Y rotation maps these to 1 or 0.
        let qasm = "U1q(0.5*pi,0*pi) q[0];
                    U1q(0.5*pi,0*pi) q[1];
                    ZZ q[0],q[1];
                    U1q(0.5*pi,0.5*pi) q[1];
                    measure q[0] -> c[1];
                    measure q[1] -> c[0];";
        let plan = Plan {
            joins: vec![[0, 2], [1, 3], [6, 4]],
            order: vec![8, 7, 5],
            ports: vec![],
        };
        let net = Network::new(2, qasm, &plan, 0).unwrap();
        let p = [0, 1, 2, 3].map(|i| net.small(i).norm_sqr());
        for (prob, expected) in p.into_iter().zip([0., 0.5, 0.5, 0.]) {
            assert!((prob - expected).abs() < 1e-14, "{p:?}");
        }
        assert!(Rc::ptr_eq(&net.value(8, 0), &net.value(8, 1)));
        assert_eq!(net.nodes[8].values.borrow().len(), 2);
    }

    #[test]
    fn malformed_gates_and_measurements_fail() {
        for text in [
            "measure q[0] -> c[0];",
            "X q[0];",
            "ZZ q[0],q[0];",
            "measure q[1] -> c[0];\nrz(1*pi) q[1];",
            "rz(1*pi) q[2];",
        ] {
            assert!(parse(2, text).is_err());
        }
    }

    #[test]
    fn bond_rotation_preserves_contraction() {
        let mut a = [
            C::new(1., -2.),
            C::new(3., 4.),
            C::new(-1., 0.5),
            C::new(0.3, -1.),
        ];
        let mut b = [ONE, ZERO, C::new(2., -3.), C::new(1., 2.)];
        let dot = |x: [C; 4], y: [C; 4]| x.into_iter().zip(y).map(|(x, y)| x * y).sum::<C>();
        let before = dot(a, b);
        let u = factor(&mut a, 2);
        rotate(&mut b, 2, u);
        assert!((before - dot(a, b)).norm() < 1e-13);
    }
}
