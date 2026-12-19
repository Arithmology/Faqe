//! QASM to rank-three wire tensors. Axis zero is the low bit of each index.
use super::{Plan, C};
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

struct Join {
    a: usize,
    b: usize,
    left: Vec<usize>,
    right: Vec<usize>,
    shared: Vec<(usize, usize)>,
}
impl Join {
    fn new(a: usize, b: usize, nodes: &[Node]) -> (Self, Vec<usize>) {
        let x = &nodes[a].axes;
        let y = &nodes[b].axes;
        let (both, mut out): (Vec<_>, Vec<_>) = x.iter().copied().partition(|k| y.contains(k));
        let extra: Vec<_> = y.iter().copied().filter(|k| !x.contains(k)).collect();
        let left = offsets(x, &out);
        let right = offsets(y, &extra);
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
            },
            out,
        )
    }
    fn eval(&self, x: &[C], y: &[C]) -> Data {
        let mut v = Vec::with_capacity(self.left.len() * self.right.len());
        // Pack only the wider joins. One coefficient advances eight independent
        // amplitudes while the small input stays in cache.
        if self.left.len() >= 8 && self.right.len() * self.shared.len() >= 32 {
            let blocks = self.left.len() / 8;
            let mut rows = Vec::with_capacity(blocks * self.shared.len());
            for tile in self.left.chunks_exact(8) {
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

fn wire((a, b): (C, C)) -> [C; 4] {
    [a, -b.conj(), b, a.conj()]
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
        let (s, c) = (theta * 0.5).sin_cos();
        if matches!(name, "ZZ" | "RZZ") {
            let j = idx.next().context("missing second wire")??;
            ensure!(i != j && bit[j] == 0, "invalid interaction");
            let d = C::new(c, -s);
            for (p, q) in [i, j].into_iter().enumerate() {
                let u = wire(pending[q]);
                let mut data = vec![ZERO; 8];
                for (k, v) in data.iter_mut().enumerate() {
                    let same = (k >> 1) & 1 == k >> 2;
                    *v = u[k & 3]
                        * match (p, same) {
                            (0, true) => ONE,
                            (0, false) => ZERO,
                            (_, true) => d,
                            (_, false) => d.conj(),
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
                let (y, x) = args[1].sin_cos();
                (C::new(c, 0.), C::new(s * y, -s * x))
            };
            let (a, b) = pending[i];
            pending[i] = (p * a - q.conj() * b, q * a + p.conj() * b);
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
struct Port {
    node: usize,
    edge: usize,
    step: usize,
    mask: u32,
    incoming: Vec<(usize, usize)>,
    cache: HashMap<u32, (Data, [C; 4])>,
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
    small: Option<(Join, Vec<usize>)>,
    pub axes: Vec<Vec<usize>>,
    pub bound: usize,
}

impl Network {
    pub fn new(n: usize, qasm: &str, plan: &Plan) -> Result<Self> {
        let mut nodes = parse(n, qasm)?;
        ensure!(
            nodes.len() == plan.joins.len() + plan.order.len(),
            "topology length mismatch"
        );
        for &[a, b] in &plan.joins {
            let (op, axes) = Join::new(a, b, &nodes);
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
        if n <= 20 {
            let [a, b, c] = order[..] else {
                bail!("bad tree")
            };
            let (op, out) = Join::new(a, b, &nodes);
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
                bound += ((16 << axes[node].len()) + 64) << mask.count_ones();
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
                    cache: HashMap::new(),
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
        ensure!(bound <= 224 << 20, "tensor cache exceeds budget");
        Ok(Self {
            nodes,
            order,
            ports,
            hub,
            small,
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
        let (op, perm) = self.small.as_ref().unwrap();
        let x = op.eval(&self.value(op.a, w), &self.value(op.b, w));
        let y = self.value(self.order[2], w);
        x.iter().zip(perm).map(|(a, &i)| *a * y[i]).sum()
    }
    pub fn factors(&mut self, w: u32) -> Vec<Data> {
        let mut chain: Vec<_> = self.order.iter().map(|&i| self.value(i, w)).collect();
        let mut changes = Vec::with_capacity(self.ports.len());
        for p in &mut self.ports {
            let key = w & p.mask;
            let (q, u) = p.cache.entry(key).or_insert_with(|| {
                let mut v = chain[p.node].to_vec();
                for &(i, step) in &p.incoming {
                    rotate(&mut v, step, changes[i]);
                }
                let u = factor(&mut v, p.step);
                (v.into(), u)
            });
            chain[p.node] = q.clone();
            changes.push(*u)
        }
        let mut center = if self.order[1] == 0 {
            vec![ONE, ZERO, ZERO, ONE]
        } else {
            chain[1].to_vec()
        };
        for &(i, step) in &self.hub {
            rotate(&mut center, step, changes[i]);
        }
        chain[1] = center.into();
        chain
    }
}
