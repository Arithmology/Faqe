//! Residual Gaussian-integer tensor contraction. Reserve complete separator
//! tables by scope, populate them only on demand, then walk remaining paths.
use super::*;
use std::collections::BTreeSet;

struct Node {
    axes: Vec<usize>,
    table: Vec<Z>,
    bit: usize,
    children: Vec<usize>,
}
struct Cursor {
    bits: Vec<bool>,
    nodes: Vec<Node>,
    roots: BTreeSet<usize>,
    incident: Vec<BTreeSet<usize>>,
    live: HashMap<usize, Z>,
    cache: HashMap<(usize, usize), Z>,
    product: Z,
    zeros: usize,
    updates: u64,
    products: u64,
    divisions: u64,
    paths: u64,
}

impl Cursor {
    fn add(&mut self, node: Node) {
        let j = self.nodes.len();
        for &v in &node.axes {
            self.incident[v].insert(j);
        }
        self.roots.insert(j);
        self.nodes.push(node)
    }
    fn scope(&self, v: usize) -> BTreeSet<usize> {
        self.incident[v]
            .iter()
            .flat_map(|&j| self.nodes[j].axes.iter().copied())
            .filter(|&q| q != v)
            .collect()
    }
    fn value(&mut self, id: usize) -> Z {
        // Iterative postorder keeps deep narrow circuits off the call stack.
        enum Work {
            Visit(usize),
            Term(usize, usize, bool, usize, Z),
            Sum(usize, usize, Z),
        }
        let mut stack = vec![Work::Visit(id)];
        let mut result = Z::one();
        while let Some(action) = stack.pop() {
            match action {
                Work::Visit(j) => {
                    let node = &self.nodes[j];
                    let key = node
                        .axes
                        .iter()
                        .enumerate()
                        .map(|(i, &a)| usize::from(self.bits[a]) << i)
                        .sum();
                    if !node.table.is_empty() {
                        result.clone_from(&node.table[key])
                    } else if let Some(v) = self.cache.get(&(j, key)) {
                        result.clone_from(v)
                    } else {
                        stack.push(Work::Sum(j, key, Z::zero()));
                        stack.push(Work::Term(j, key, false, 0, Z::one()));
                    }
                }
                Work::Term(j, key, flag, k, mut product) => {
                    if k > 0 {
                        if product.is_one() {
                            product.clone_from(&result)
                        } else if !result.is_one() {
                            product *= &result;
                            self.products += 1
                        }
                    }
                    if product.is_zero() || k == self.nodes[j].children.len() {
                        result = product
                    } else {
                        self.bits[self.nodes[j].bit] = flag;
                        stack.push(Work::Term(j, key, flag, k + 1, product));
                        stack.push(Work::Visit(self.nodes[j].children[k]));
                    }
                }
                Work::Sum(j, key, first) => {
                    result += first;
                    if self.bits[self.nodes[j].bit] {
                        self.cache.insert((j, key), result.clone());
                    } else {
                        stack.push(Work::Sum(j, key, result.clone()));
                        stack.push(Work::Term(j, key, true, 0, Z::one()));
                    }
                }
            }
        }
        result
    }
    fn replace(&mut self, j: usize) {
        let v = self.value(j);
        let old = self.live.entry(j).or_insert_with(Z::one);
        if *old == v {
            return;
        }
        self.updates += 1;
        if old.is_zero() {
            self.zeros -= 1
        } else if !old.is_one() {
            let denom = old.norm_sqr();
            let num = &self.product * old.conj();
            self.product = Z::new(num.re / &denom, num.im / &denom);
            self.divisions += 1;
        }
        if v.is_zero() {
            self.zeros += 1
        } else if !v.is_one() {
            self.product *= &v;
            self.products += 1;
        }
        *old = v;
    }
}
pub(super) fn contract(
    net: Network,
    k: usize,
    r: &mut Mt,
    limit: usize,
) -> Result<(Vec<U>, Value)> {
    let mut c = Cursor {
        bits: vec![false; net.nv],
        nodes: vec![],
        roots: BTreeSet::new(),
        incident: vec![BTreeSet::new(); net.nv],
        live: HashMap::new(),
        cache: HashMap::new(),
        product: Z::one(),
        zeros: 0,
        updates: 0,
        products: 0,
        divisions: 0,
        paths: 0,
    };
    for f in net.factors {
        c.add(Node {
            axes: f.axes,
            table: f.table,
            children: vec![],
            bit: 0,
        })
    }
    let mut hidden: BTreeSet<_> = (0..net.nv).collect();
    for &(i, _) in &net.outputs {
        hidden.remove(&i);
    }
    let mut order: BTreeSet<_> = hidden.iter().map(|&v| (c.scope(v).len(), v)).collect();
    let mut spent = 0;
    while let Some((w, v)) = order.pop_first() {
        if w > 16 || spent + (1 << w) > limit {
            break;
        }
        spent += 1 << w;
        let axes = c.scope(v);
        hidden.remove(&v);
        for &q in &axes {
            if hidden.contains(&q) {
                order.remove(&(c.scope(q).len(), q));
            }
        }
        let children = c.incident[v].iter().copied().collect::<Vec<_>>();
        for &j in &children {
            for &q in &c.nodes[j].axes {
                c.incident[q].remove(&j);
            }
            c.roots.remove(&j);
        }
        c.add(Node {
            axes: axes.iter().copied().collect(),
            table: vec![],
            children,
            bit: v,
        });
        for q in axes {
            if hidden.contains(&q) {
                order.insert((c.scope(q).len(), q));
            }
        }
    }
    ensure!(hidden.len() <= 20, "more than 20 residual circuit bits");
    let mut aux: Vec<_> = hidden.into_iter().collect();
    aux.sort_by_key(|&q| c.incident[q].len());
    let (words, mut stats) = super::draw(net.n, k, net.outputs.len(), &net.z, r, |index| {
        let mut word = net.fixed.clone();
        let mut affected = if c.paths == 0 {
            c.roots.clone()
        } else {
            BTreeSet::new()
        };
        for (i, &(v, q)) in net.outputs.iter().enumerate() {
            let bit = index.bit(i as u64);
            if bit {
                word ^= U::one() << q
            }
            if c.bits[v] != bit {
                c.bits[v] = bit;
                affected.extend(&c.incident[v])
            }
        }
        for j in affected {
            c.replace(j)
        }
        let mut amp = Z::zero();
        for i in 0usize..1usize << aux.len() {
            if i > 0 {
                let b = aux[i.trailing_zeros() as usize];
                c.bits[b] ^= true;
                for j in c.incident[b].clone() {
                    c.replace(j)
                }
            }
            c.paths += 1;
            if c.zeros == 0 {
                amp += &c.product
            }
        }
        (word, norm(&amp))
    })?;
    ensure!(c.cache.len() <= spent, "invalid contraction budget");
    for (name, v) in [
        ("paths", c.paths),
        ("cells", c.cache.len() as u64),
        ("updates", c.updates),
        ("products", c.products),
        ("divisions", c.divisions),
    ] {
        stats[name] = json!(v)
    }
    stats["method"] = json!("general");
    Ok((words, stats))
}
