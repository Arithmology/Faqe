//! Verification-only command. No captured observations enter a fresh run.
#![forbid(unsafe_code)]
use anyhow::{ensure, Context, Result};
use faqe::rcs::{sample, Archive};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Read;

#[derive(Deserialize)]
struct Trace {
    seed: u128,
    size: u64,
    count: usize,
    inputs: Vec<(u32, f64)>,
    row: Value,
}
fn replay() -> Result<Value> {
    let file = std::fs::File::open(format!(
        "verification/rcs-{}.json.gz",
        if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "x86_64"
        }
    ))?;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(file).read_to_end(&mut bytes)?;
    let cases: Vec<Trace> = serde_json::from_slice(&bytes)?;
    let (mut rows, mut hw, mut score, mut calls) = (vec![], 0., 0., 0);
    for case in cases {
        let mut stream = case.inputs.iter();
        let (words, selected) = sample(case.size, case.seed, case.count, |word| {
            let &(expected, p) = stream.next().context("missing score")?;
            ensure!(word == expected, "score request mismatch");
            Ok(p)
        })?;
        ensure!(stream.next().is_none(), "unused scores");
        let mut row = case.row;
        let local = selected.iter().sum::<f64>() / case.count as f64 - 1.;
        score += local;
        hw += row["hardware"].as_f64().unwrap();
        calls += case.inputs.len();
        row["words"] = json!(words);
        row["selected"] = json!(selected);
        row["local"] = json!(local);
        rows.push(row);
    }
    Ok(
        json!({"cases":rows.len(),"calls":calls,"hardware":hw/rows.len()as f64,"local":score/rows.len()as f64,"circuits":rows}),
    )
}
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let command = args.next().context("expected replay or width")?;
    if command == "replay" {
        println!("{}", replay()?);
        return Ok(());
    }
    let n: usize = command.parse()?;
    let source = Archive::load(n)?;
    let i: usize = args.next().context("missing index")?.parse()?;
    if let Some(words) = args.next() {
        let mut engine = source.compile(i, args.next().as_deref() != Some("cpu"))?;
        let mut out = vec![];
        for w in words.split(',') {
            let w = w.parse()?;
            out.push((w, engine.score(w)?));
        }
        println!("{}", json!({"engine":engine.backend(),"inputs":out}));
    } else {
        let mut inputs = vec![];
        let row = source.run(i, |w, p| inputs.push((w, p)))?;
        println!("{}", json!({"row":row,"inputs":inputs}));
    }
    Ok(())
}
