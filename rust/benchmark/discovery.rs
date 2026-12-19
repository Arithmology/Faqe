use crate::discovery::{amplitude, backtracking, group, period, polynomial, simon};
use anyhow::{bail, ensure, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::OnceLock;

#[derive(Deserialize)]
struct Inputs {
    sudoku: Vec<Vec<Vec<i64>>>,
    cnfs: Vec<Vec<Vec<i64>>>,
    nonlinear: Vec<(Vec<u8>, usize, Vec<usize>)>,
    varied: Vec<(Vec<u32>, usize, u64, u32)>,
    aria: Vec<Value>,
    forte: Vec<Forte>,
    forte_hardware: f64,
    forte_shots: usize,
    offgrid: Vec<Vec<f64>>,
}
#[derive(Deserialize)]
struct Forte {
    state: Vec<f64>,
    bits: u32,
    repetitions: usize,
}

pub(super) fn run(name: &str) -> Result<Value> {
    static INPUTS: OnceLock<Inputs> = OnceLock::new();
    let data = INPUTS.get_or_init(|| {
        serde_json::from_reader(flate2::read::GzDecoder::new(
            &include_bytes!("../discovery.json.gz")[..],
        ))
        .expect("embedded benchmark inputs")
    });
    match name {
        "backtracking" => walk(data),
        "polynomial_learning" => poly(data),
        "simon" => aria(data),
        "amplitude_estimation" => forte(data),
        "group_testing" => pools(),
        _ => bail!("unknown discovery task"),
    }
}
fn valid(clauses: &[Vec<i64>], x: u64) -> bool {
    clauses.iter().all(|c| {
        c.iter()
            .any(|&v| (x >> (v.unsigned_abs() - 1) & 1 != 0) == (v > 0))
    })
}
fn walk(d: &Inputs) -> Result<Value> {
    let (mut puzzles, mut found, mut positive, mut wrong) = (0, 0, 0, 0);
    for (i, c) in d.sudoku.iter().enumerate() {
        if backtracking(i + 1, c, 3)?["assignment"]
            .as_u64()
            .is_some_and(|x| valid(c, x))
        {
            puzzles += 1
        }
    }
    for c in &d.cnfs {
        let r = backtracking(7, c, 6)?;
        let sat = (0..128).any(|x| valid(c, x));
        positive += usize::from(sat);
        wrong += usize::from((r["zero_phase_probability"].as_f64().unwrap() >= 0.375) != sat);
        if let Some(x) = r["assignment"].as_u64() {
            ensure!(valid(c, x), "invalid witness");
            found += 1
        }
    }
    Ok(
        json!({"mode":"control","evidence":"no_matching_hardware","scope":"4x4 Sudoku, one through nine blanks","metric":"verified_witness_rate","cases":9,"hardware":null,"reference":1.0,"local":puzzles as f64/9.,"controls":{"cases":64,"hardware":null,"satisfiable":positive,"unsatisfiable":64-positive,"verified_witnesses":found,"detector_errors":wrong}}),
    )
}
fn poly(d: &Inputs) -> Result<Value> {
    let (mut hits, mut extra) = (0, 0);
    for mask in 0..1024usize {
        let table = (0..1024)
            .map(|x| ((x & mask).count_ones() & 1) as u8)
            .collect();
        let wanted = (0..10)
            .map(|i| 1 << i)
            .filter(|v| v & mask != 0)
            .collect::<Vec<_>>();
        hits += usize::from(polynomial(table, 1)?["terms"] == json!(wanted));
    }
    for (t, k, expected) in &d.nonlinear {
        extra += usize::from(polynomial(t.clone(), *k)?["terms"] == json!(expected))
    }
    Ok(
        json!({"mode":"published","evidence":"special_case","scope":"10-bit homogeneous linear, ancilla conditioned","metric":"exact_mask_rate","cases":1024,"local":hits as f64/1024.,"hardware":0.78,"reference":1.0,"controls":{"cases":96,"hardware":null,"local":extra as f64/96.,"reference":1.0}}),
    )
}
fn pools() -> Result<Value> {
    fn check(size: usize, mask: usize, shots: usize, seed: u64) -> Result<usize> {
        let table = (0..size)
            .map(|v| u8::from(v & mask != 0))
            .collect::<Vec<_>>();
        let target = (0..size.ilog2())
            .filter(|i| mask >> i & 1 == 1)
            .collect::<Vec<_>>();
        let result = group(&table, shots, seed)?;
        Ok(usize::from(
            result["complete"] == true && result["items"] == json!(target),
        ))
    }
    let (mut hits, mut initial, mut extra) = (0, 0, 0);
    for n in [3, 5, 7] {
        hits += check(1 << n, 1, 1, n)?
    }
    for mask in (0..256usize).filter(|n| n.count_ones() >= 2) {
        initial += check(256, mask, 16, mask as u64)?;
        for seed in 0..16 {
            extra += check(256, mask, 16, seed)?
        }
    }
    Ok(
        json!({"mode":"published","evidence":"special_case","scope":"one positive item at widths 3, 5 and 7","metric":"exact_set_rate","cases":3,"local":hits as f64/3.,"hardware":(0.42+0.70+0.54)/3.,"reference":1.0,"initial_control":{"cases":247,"local":initial as f64/247.,"reference":1.0},"controls":{"hardware":null,"cases":3952,"local":extra as f64/3952.,"reference":1.0}}),
    )
}
fn aria(d: &Inputs) -> Result<Value> {
    let (mut local, mut hw, mut varied) = ([0.; 4], [0.; 4], 0);
    let mut runs = vec![];
    for (i, measured) in d.aria.iter().enumerate() {
        let n = 2 + i / 2;
        let rep = i % 2 + 1;
        let size = 1usize << n;
        let table = (0..size)
            .map(|x| (x ^ ((x & 1) * (size - 1))) as u32)
            .collect::<Vec<_>>();
        let samples = simon(&table, 8200, (1200 * n + rep) as u64)?["samples"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_u64().unwrap() as u32)
            .collect::<Vec<_>>();
        let mut hist = vec![0usize; size];
        for &x in &samples {
            hist[x as usize] += 1
        }
        let mut tv = 0.;
        let mut valid = 0.;
        for (x, &v) in hist.iter().enumerate() {
            let ideal = if x.count_ones() % 2 == 0 {
                valid += v as f64 / 8200.;
                2. / size as f64
            } else {
                0.
            };
            tv += (ideal - v as f64 / 8200.).abs() / 2.;
        }
        let batches = samples.chunks_exact(4 * n);
        let b = batches.len();
        let (mut rank, mut vote) = (0, 0);
        let mut counts = vec![0i16; size];
        for row in batches {
            rank += usize::from(period(n, row) == Some((size - 1) as u32));
            counts.fill(0);
            for &x in row {
                counts[x as usize] += 1
            }
            for bit in 0..n {
                for block in counts.chunks_exact_mut(2 << bit) {
                    let (l, r) = block.split_at_mut(1 << bit);
                    for (a, b) in l.iter_mut().zip(r) {
                        (*a, *b) = (*a + *b, *a - *b)
                    }
                }
            }
            vote += usize::from(counts[1..size - 1].iter().all(|&x| x < counts[size - 1]));
        }
        let scores = [rank as f64 / b as f64, valid, tv, vote as f64 / b as f64];
        let mut values = json!({});
        for (j, key) in ["rank", "valid", "tv", "agreement"].iter().enumerate() {
            local[j] += scores[j] / 22.;
            hw[j] += measured[key].as_f64().unwrap() / 22.;
            values[key] = json!(scores[j])
        }
        runs.push(json!({"n":n,"rep":rep,"batches":b,"local":values,"hardware":measured}));
    }
    for (t, k, s, p) in &d.varied {
        varied += usize::from(simon(t, *k, *s)?["period"] == *p)
    }
    let pair = |i: usize| json!({"local":local[i],"hardware":hw[i]});
    Ok(
        json!({"evidence":"measured","device":"IonQ Aria","scope":"all-ones periods, 4n samples per batch","metric":"exact_period_rate","cases":22,"shots":180400,"local":local[0],"hardware":hw[0],"reference":1.0,"runs":runs,"diagnostics":{"valid":pair(1),"tv":pair(2),"agreement":pair(3)},"controls":{"cases":128,"hardware":null,"local":varied as f64/128.,"reference":1.0}}),
    )
}
fn forte(d: &Inputs) -> Result<Value> {
    fn loss(state: &[f64], good: &[usize], bits: u32) -> Result<f64> {
        let target = good.iter().map(|&i| state[i] * state[i]).sum::<f64>()
            / state.iter().map(|x| x * x).sum::<f64>();
        let r = amplitude(state, good, bits)?;
        Ok(r["values"]
            .as_array()
            .unwrap()
            .iter()
            .zip(r["probabilities"].as_array().unwrap())
            .map(|(x, p)| (x.as_f64().unwrap() - target).abs() * p.as_f64().unwrap())
            .sum())
    }
    let (mut local, mut off) = (0., 0.);
    for case in &d.forte {
        local += case.repetitions as f64 * loss(&case.state, &[2, 3], case.bits)?
    }
    for x in &d.offgrid {
        off += loss(x, &[1, 3, 5, 7, 9, 11, 13, 15], 5)?
    }
    Ok(
        json!({"evidence":"measured","device":"IonQ Forte","scope":"4–7 qubits, variants weighted by shots","metric":"expected_single_shot_absolute_error","cases":22,"circuits":9,"shots":d.forte_shots,"local":local/22.,"hardware":d.forte_hardware,"reference":0.0,"controls":{"cases":128,"local":off/128.,"hardware":null,"reference":0.0}}),
    )
}
