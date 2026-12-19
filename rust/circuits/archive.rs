//! Numerical contraction of the checksum-pinned H2 gate programs.
pub use super::sampler::sample;
use crate::benchmark::fetch;
use anyhow::{ensure, Context, Result};
use num::Complex;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::Instant;

#[cfg(target_os = "macos")]
mod device;
mod maps;
mod network;
type C = Complex<f64>;
use maps::{Layout, Pair};
use network::Network;

#[derive(Deserialize)]
struct Plan {
    joins: Vec<[usize; 2]>,
    order: Vec<usize>,
    ports: Vec<[usize; 2]>,
}

#[derive(Deserialize)]
struct Shots {
    c: Vec<String>,
}
#[derive(Deserialize)]
struct Source {
    qasm_rebased: BTreeMap<String, String>,
    qasm_compiled: BTreeMap<String, String>,
    exp_results: BTreeMap<String, Shots>,
    bitstring_probs: BTreeMap<String, BTreeMap<String, f64>>,
}
pub struct Archive {
    n: usize,
    programs: BTreeMap<String, String>,
    hardware: [f64; 10],
}

impl Archive {
    pub fn load(n: usize) -> Result<Self> {
        ensure!(
            (12..=32).contains(&n) && n % 4 == 0,
            "unsupported RCS width"
        );
        let s: Source =
            serde_json::from_slice(&fetch(&format!("RCS_N{n}_Experiment_10Circuits.json"))?)?;
        let mut hardware = [0.; 10];
        for (i, h) in hardware.iter_mut().enumerate() {
            let k = i.to_string();
            let shots = &s.exp_results[&k].c;
            let probs = &s.bitstring_probs[&k];
            *h = shots.iter().map(|w| probs[w]).sum::<f64>() * (1u64 << n) as f64
                / shots.len() as f64
                - 1.;
        }
        Ok(Self {
            n,
            programs: if n == 12 {
                s.qasm_rebased
            } else {
                s.qasm_compiled
            },
            hardware,
        })
    }
    pub fn circuit(&self, i: usize) -> Result<Circuit> {
        self.compile(i, true)
    }
    pub fn compile(&self, i: usize, accelerate: bool) -> Result<Circuit> {
        static PLANS: OnceLock<Vec<Plan>> = OnceLock::new();
        let p = &PLANS
            .get_or_init(|| serde_json::from_str(include_str!("archive/plans.json")).unwrap())
            [self.n / 4 - 3];
        let qasm = self
            .programs
            .get(&i.to_string())
            .context("unknown circuit")?;
        let net = Network::new(self.n, qasm, p)?;
        let wide = if self.n >= 24 {
            Some(Wide::new(Layout::new(&net.axes, self.n)?, accelerate)?)
        } else {
            None
        };
        Ok(Circuit {
            n: self.n,
            net,
            wide,
        })
    }
    pub fn run(&self, i: usize, mut observe: impl FnMut(u32, f64)) -> Result<Value> {
        let start = Instant::now();
        let n = self.n;
        let mut engine = self.circuit(i)?;
        let mut calls = 0;
        let (words, selected) = sample(
            1u64 << n,
            202612170000 + 100 * n as u128 + i as u128,
            100,
            |w| {
                let p = engine.score(w)?;
                calls += 1;
                observe(w, p);
                Ok(p)
            },
        )?;
        let local = selected.iter().sum::<f64>() / 100. - 1.;
        Ok(
            json!({"n":n,"index":i,"calls":calls,"words":words,"selected":selected,"local":local,"hardware":self.hardware[i],"seconds":start.elapsed().as_secs_f64(),"engine":engine.backend(),"cache_limit_bytes":engine.net.bound}),
        )
    }
}
struct Wide {
    #[cfg(target_os = "macos")]
    gpu: Option<device::DeviceMaps>,
    layout: Layout,
    buf: Vec<Pair>,
    state: Vec<f32>,
    out: Vec<Pair>,
}
impl Wide {
    fn new(layout: Layout, _accelerate: bool) -> Result<Self> {
        #[cfg(target_os = "macos")]
        let gpu = if _accelerate {
            device::DeviceMaps::new(&layout)?
        } else {
            None
        };
        #[cfg(target_os = "macos")]
        let cpu = gpu.is_none();
        #[cfg(not(target_os = "macos"))]
        let cpu = true;
        let state = vec![0.; if cpu { 2 * layout.cells } else { 0 }];
        let buf = vec![[0.; 2]; *layout.base.last().unwrap()];
        let out = vec![[0.; 2]; layout.end.len() * layout.slices];
        Ok(Self {
            layout,
            buf,
            state,
            out,
            #[cfg(target_os = "macos")]
            gpu,
        })
    }
}
pub struct Circuit {
    n: usize,
    net: Network,
    wide: Option<Wide>,
}
impl Circuit {
    pub fn backend(&self) -> &'static str {
        if let Some(w) = &self.wide {
            if w.state.is_empty() {
                "metal"
            } else {
                "cpu"
            }
        } else {
            "tree"
        }
    }
    pub fn score(&mut self, word: u32) -> Result<f64> {
        ensure!((word as u64) < (1u64 << self.n), "word outside circuit");
        let z = if let Some(w) = &mut self.wide {
            w.layout.pack(&self.net.factors(word), &mut w.buf);
            #[cfg(target_os = "macos")]
            let z = if let Some(dev) = &w.gpu {
                dev.run(&w.layout, &w.buf)?
            } else {
                w.layout.cpu(&w.buf, &mut w.state, &mut w.out)
            };
            #[cfg(not(target_os = "macos"))]
            let z = w.layout.cpu(&w.buf, &mut w.state, &mut w.out);
            z
        } else {
            self.net.small(word)
        };
        let p = z.norm_sqr() * (1u64 << self.n) as f64;
        ensure!(p.is_finite(), "nonfinite probability");
        Ok(p)
    }
}
pub(crate) fn benchmark(width: Option<usize>) -> Result<Value> {
    let mut rows = vec![];
    let (mut hw, mut score, mut calls) = (0., 0., 0u64);
    for n in (12..=32)
        .step_by(4)
        .filter(|&n| width.is_none_or(|w| n == w))
    {
        let a = Archive::load(n)?;
        for i in 0..10 {
            let row = a.run(i, |_, _| {})?;
            score += row["local"].as_f64().unwrap();
            hw += row["hardware"].as_f64().unwrap();
            calls += row["calls"].as_u64().unwrap();
            rows.push(row);
        }
    }
    ensure!(!rows.is_empty(), "unsupported RCS width");
    Ok(
        json!({"metric":"linear_xeb","backend":"fresh","cases":rows.len(),"calls":calls,"hardware":hw/rows.len()as f64,"local":score/rows.len()as f64,"circuits":rows}),
    )
}
