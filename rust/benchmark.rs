//! Reproducible, hardware-independent replay. Archive records and reference
//! quantities never enter a solver except as declared problem inputs.
use crate::{chemistry, circuits, kernels, lattice, optimization, TASKS};
use anyhow::{bail, ensure, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
mod data;
mod discovery;
pub(crate) use data::fetch;

pub fn benchmark(name: &str, width: Option<usize>, backend: &str) -> Result<Value> {
    ensure!(
        if name == "rcs" {
            matches!(backend, "auto" | "fresh")
        } else {
            width.is_none() && backend == "auto"
        },
        "invalid benchmark options"
    );
    let start = std::time::Instant::now();
    let mut report = match name {
        "maxcut" => cut()?,
        "independent_set" => mis()?,
        "knapsack" => pack()?,
        "spin" => spin()?,
        "nitrogen" => nitrogen()?,
        "rcs" => circuits::archive::benchmark(width)?,
        "discovery" => {
            json!({"mode":"suite","results":TASKS[6..].iter().map(|t|benchmark(t,None,"auto")).collect::<Result<Vec<_>>>()?})
        }
        t if TASKS.contains(&t) => discovery::run(t)?,
        _ => bail!("unknown benchmark"),
    };
    report["task"] = json!(name);
    if report["mode"].is_null() {
        report["mode"] = json!("archive")
    }
    report["elapsed_seconds"] = json!(start.elapsed().as_secs_f64());
    Ok(report)
}

#[derive(Deserialize)]
struct Graph {
    n: usize,
    edges: Vec<optimization::Edge>,
    mapping: Vec<usize>,
    low: f64,
    high: f64,
    counts: BTreeMap<String, usize>,
}
fn cut() -> Result<Value> {
    macro_rules! group{($prefix:literal,$($n:literal),*)=>{[$(&include_bytes!(concat!("../src/faqe/data/maxcut/",$prefix,"-",$n,".json.gz"))[..]),*]}}
    macro_rules! ten {
        ($p:literal) => {
            group!($p, "0", "1", "2", "3", "4", "5", "6", "7", "8", "9")
        };
    }
    let (mut local, mut hw) = (0., 0.);
    let mut scores = vec![];
    for (g, files) in [ten!("40"), ten!("144"), ten!("er"), ten!("105")]
        .iter()
        .enumerate()
    {
        for (i, &file) in files.iter().enumerate() {
            let graph: Graph = serde_json::from_reader(flate2::read::GzDecoder::new(file))?;
            let scale = |x: f64| (x - graph.low) / (graph.high - graph.low);
            for r in 0..5 {
                let seed = 2026121702 + 10000 * g + 100 * i + r;
                // The hardware shots are raw, so compare raw samples.
                let v = optimization::cut(graph.n, &graph.edges, seed as u64, 4096, false)?;
                let score = v["best"].as_f64().unwrap();
                scores.push(score);
                local += scale(score);
            }
            let mut best = f64::NEG_INFINITY;
            for x in graph.counts.keys() {
                let bit = |j: usize| x.as_bytes()[x.len() - 1 - graph.mapping[j]];
                best = best.max(
                    graph
                        .edges
                        .iter()
                        .filter(|&&(i, j, _)| bit(i) != bit(j))
                        .map(|&(_, _, w)| w)
                        .sum(),
                );
            }
            hw += scale(best);
            let mut x = vec![0; graph.n];
            let proof = optimization::exact::cut(graph.n, &graph.edges, &mut x);
            let largest = optimization::weight(&graph.edges, &x);
            ensure!(
                proof.is_some() && (largest - graph.high).abs() < 1e-9,
                "published maximum not proven"
            );
        }
    }
    Ok(
        json!({"cases":40,"metric":"fraction_of_cut_range","local":local/200.,"hardware":hw/40.,"scores":scores,"reference":1.0,"reference_method":"published maxima, each proven by vertex elimination"}),
    )
}
fn pack() -> Result<Value> {
    macro_rules! cases{($($name:literal),*)=>{[$((include_str!(concat!("../src/faqe/data/knapsack/",$name,".dat")),include_str!(concat!("../src/faqe/data/knapsack/",$name,"_dat.json")))),*]}}
    let files = cases!(
        "hp1", "hp2", "pb1", "pb2", "pb4", "pb5", "pet2", "pet3", "pet4", "pet5", "pet6", "pet7"
    );
    let mut totals = [0.; 3];
    let mut scores = vec![];
    for (i, (file, archive)) in files.into_iter().enumerate() {
        let t = file
            .split_whitespace()
            .map(str::parse::<u64>)
            .collect::<Result<Vec<_>, _>>()?;
        let (n, m, opt) = (t[0] as usize, t[1] as usize, t[2] as f64);
        let weights = t[3 + n..t.len() - m]
            .chunks_exact(n)
            .map(|w| w.to_vec())
            .collect::<Vec<_>>();
        let p = optimization::Pack::new(&t[3..3 + n], &weights, &t[t.len() - m..])?;
        ensure!(p.optimum() == Some(t[2]), "published optimum not proven");
        let mut evaluate = |raw: &[u8], side: usize| -> Result<()> {
            let v = p.metrics(raw)?["best"].as_u64().unwrap();
            scores.push(v);
            totals[side] += v as f64 / opt;
            Ok(())
        };
        for method in 0..2 {
            for r in 0..5 {
                let x = p.sample((20261217 + 10 * i + r) as u64, 1000, method == 1);
                evaluate(&x, method)?
            }
        }
        let mut raw = vec![];
        let d: Value = serde_json::from_str(archive)?;
        for (s, count) in d["raw_bitstring_counts"].as_object().unwrap() {
            for _ in 0..count.as_u64().unwrap() {
                raw.extend(s.as_bytes()[..n].iter().map(|b| b - b'0'))
            }
        }
        evaluate(&raw, 2)?;
    }
    Ok(
        json!({"cases":12,"metric":"fraction_of_optimum","local":totals[0]/60.,"hardware":totals[2]/12.,"random_repaired":totals[1]/60.,"reference":1.0,"reference_method":"published optima, each proven by branch and bound","scores":scores}),
    )
}
fn mis() -> Result<Value> {
    let patterns = lattice::patterns();
    let mut total = [0.; 3];
    let mut count = 0;
    for i in 1..=45 {
        let data = data::lattice(i)?;
        lattice::compare(&data, i, &patterns, |opt, x, y, g| {
            for (s, v) in total.iter_mut().zip([x, y, g]) {
                *s += v as f64 / opt as f64
            }
            count += 1
        })
    }
    ensure!(count == 582563, "array count mismatch");
    let [local, hardware, greedy] = total.map(|v| v / count as f64);
    Ok(
        json!({"cases":count,"metric":"fraction_of_optimum","local":local,"hardware":hardware,"greedy":greedy,"reference":1.0,"reference_method":"column DP"}),
    )
}
fn spin() -> Result<Value> {
    let file: BTreeMap<String, Vec<String>> = serde_json::from_slice(&fetch("arb_ON_jobs.json")?)?;
    let mut data = vec![];
    for (t, words) in file {
        let hw = words
            .iter()
            .map(|s| 1. - s.bytes().filter(|&b| b == b'1').count() as f64 / 16.)
            .sum::<f64>()
            / words.len() as f64;
        data.push((t[..t.len() - 1].parse::<f64>()?, hw));
    }
    data.sort_by(|a, b| a.0.total_cmp(&b.0));
    let times = data.iter().map(|x| x.0).collect::<Vec<_>>();
    let mut result = vec![0.; times.len()];
    ensure!(
        kernels::spin::simulation(32, &times, &mut result, f64::sin_cos, f64::sqrt),
        "invalid spin archive"
    );
    let (mut local, mut measured) = (0., 0.);
    for (&(t, hw), &x) in data.iter().zip(&result) {
        let reference = (0..32)
            .map(|i| {
                let (s, c) = ((2 * i + 1) as f64 * std::f64::consts::PI / 32.).sin_cos();
                let (u, v) = (0.4 - 2. * c, 2. * s);
                let e = u.hypot(v);
                (u * u + v * v * (2. * t * e).cos()) / (e * e)
            })
            .sum::<f64>()
            / 32.;
        local += (x - reference).abs();
        measured += (hw - reference).abs();
    }
    let n = times.len();
    Ok(
        json!({"cases":n,"metric":"magnetization_mae","local":local/n as f64,"hardware":measured/n as f64,"reference":0.0,"reference_method":"momentum sum","magnetization":result}),
    )
}
fn nitrogen() -> Result<Value> {
    fn table(name: &str, skip: usize) -> Result<Vec<Vec<f64>>> {
        let data = fetch(name)?;
        Ok(std::str::from_utf8(&data)?
            .lines()
            .skip(skip)
            .filter(|s| !s.trim().is_empty())
            .map(|line| {
                line.split_whitespace()
                    .map(str::parse::<f64>)
                    .collect::<Result<Vec<_>, _>>()
            })
            .collect::<Result<_, _>>()?)
    }
    let reference = table("energies_n2_6-31g.txt", 1)?;
    let hw = table("sqd_energies_d-4M.txt", 0)?;
    ensure!(reference.len() == 24 && hw.len() == 24, "missing bond");
    let (mut errors, mut recovered) = ([0.; 2], [0.; 2]);
    let mut energies = vec![];
    let mut work = chemistry::Workspace::default();
    for (r, h) in reference.iter().zip(hw) {
        ensure!((r[0] - h[0]).abs() < 1e-10, "bond mismatch");
        let text = fetch(&format!("R_16_{:.2}_fcidump.txt", r[0]))?;
        let e = chemistry::archive(std::str::from_utf8(&text)?, &mut work)?;
        energies.push(e);
        let fci = *r.last().unwrap();
        for (i, x) in [e, h[1]].into_iter().enumerate() {
            errors[i] += (x - fci).abs() * 1000. / 24.;
            recovered[i] += (r[1] - x) / (r[1] - fci) / 24.;
        }
    }
    Ok(
        json!({"cases":24,"metric":"mae_millihartree","local":errors[0],"hardware":errors[1],"reference":0.0,"reference_method":"archived FCI","energies":energies,"correlation_recovered":{"local":recovered[0],"hardware":recovered[1]}}),
    )
}
