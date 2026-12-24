#![forbid(unsafe_code)]
use faqe::{catalog, example, solve, TASKS};
use serde_json::json;

#[test]
fn inventory() {
    let data = catalog();
    let mapping = data["schema"]["discriminator"]["mapping"]
        .as_object()
        .unwrap();
    let examples = data["examples"].as_object().unwrap();
    assert_eq!(examples.len(), TASKS.len());
    assert_eq!(mapping.len(), TASKS.len());
    for name in TASKS {
        assert!(mapping.contains_key(name) && examples.contains_key(name));
        let out = example(name).unwrap();
        assert_eq!(out["task"], name);
    }
}
#[test]
fn invalid_inputs() {
    for req in [
        json!({"task":"maxcut","n":true,"edges":[]}),
        json!({"task":"maxcut","n":4,"edges":[[0,4,0]]}),
        json!({"task":"maxcut","n":2,"edges":[[0,1,1]],"refine":1}),
        json!({"task":"independent_set","n":4,"edges":[[1,1]]}),
        json!({"task":"knapsack","values":[5],"weights":[[2]],"capacity":[0]}),
        json!({"task":"knapsack","values":[5],"weights":[[2,3]],"capacity":[1]}),
        json!({"task":"spin","times":[-1]}),
        json!({"task":"nitrogen","bond_angstrom":1.1,"path":"/tmp/forbidden"}),
        json!({"task":"rcs","n":5,"family":"cycle"}),
        json!({"task":"rcs","n":2,"gates":[{"q":0,"other":0,"d":[1,0]}]}),
        json!({"task":"rcs","n":2,"gates":[{"q":2,"a":[1,0],"b":[1,0]}]}),
        json!({"task":"rcs","n":2,"gates":[{"q":1,"a":[0,0],"b":[0,0]}]}),
        json!({"task":"backtracking","n":1,"clauses":[[0]]}),
        json!({"task":"polynomial_learning","table":[1,1,1]}),
        json!({"task":"simon","table":[0,0,1,2]}),
        json!({"task":"amplitude_estimation","amplitudes":[1,2],"good":[1,1]}),
        json!({"task":"group_testing","table":[1,0]}),
    ] {
        assert!(solve(req.clone()).is_err(), "accepted {req}")
    }
}

#[test]
fn deterministic_support() {
    let x = solve(json!({"task":"rcs","n":2,"gates":[{"q":0,"a":[0,0],"b":[1,0]}]})).unwrap();
    assert_eq!(x["counts"], json!({"01":100}));
    for family in ["pairs", "cycle", "clique"] {
        let r = solve(json!({"task":"rcs","family":family,"n":128,"shots":20})).unwrap();
        assert_eq!(r["stats"]["paths"], 0);
        assert_eq!(r["stats"]["calls"], 0);
    }
    let y = solve(json!({"task":"rcs","family":"pairs","n":4,"cells":0})).unwrap();
    assert_eq!(y["stats"]["cells"], 0);
}

type Edge = (usize, usize, f64);
fn value(edges: &[Edge], x: &[u64]) -> f64 {
    edges.iter().filter(|e| x[e.0] != x[e.1]).map(|e| e.2).sum()
}
// Solve with and without refinement and check each answer against its own score.
fn cuts(n: usize, edges: &[Edge], shots: usize) -> [(f64, Vec<u64>); 2] {
    [false, true].map(|refine| {
        let req =
            json!({"task":"maxcut","n":n,"edges":edges,"shots":shots,"seed":n,"refine":refine});
        let out = solve(req).unwrap();
        let x: Vec<u64> = serde_json::from_value(out["answer"].clone()).unwrap();
        let best = out["best"].as_f64().unwrap();
        assert_eq!(best, value(edges, &x));
        (best, x)
    })
}

#[test]
fn refined_cuts() {
    let mut state = 741u64;
    let mut draw = move |k: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (state >> 33) % k
    };
    // Dense and sparse, signed and unsigned, on both sides of the three-edge limit.
    for (n, gap, signed) in [
        (70, 2, true),
        (70, 2, false),
        (300, 150, true),
        (9, 2, true),
    ] {
        let mut edges = vec![];
        for i in 0..n {
            for j in 0..i {
                if draw(gap) == 0 {
                    let w = 1. + draw(3) as f64;
                    edges.push((i, j, if signed && draw(2) == 0 { -w } else { w }));
                }
            }
        }
        let [raw, refined] = cuts(n, &edges, 300);
        assert!(refined.0 >= raw.0);
        if refined.0 == raw.0 {
            assert_eq!(refined.1, raw.1, "a tie must keep the raw answer");
        }
        for i in 0..n {
            let mut x = refined.1.clone();
            x[i] ^= 1;
            assert!(value(&edges, &x) <= refined.0, "flipping {i} still helps");
        }
        if n == 70 {
            assert!(refined.0 > raw.0);
            // Refinement is the default, and the unit of the weights does not matter.
            // These graphs are too dense for a proof.
            for scale in [1., 2f64.powi(-200), 2f64.powi(200)] {
                let edges: Vec<Edge> = edges.iter().map(|&(i, j, w)| (i, j, w * scale)).collect();
                let out = solve(json!({"task":"maxcut","n":n,"edges":edges,"shots":300,"seed":n}))
                    .unwrap();
                assert_eq!(out["answer"], json!(refined.1));
                assert!(out["proof"].is_null());
            }
        }
    }
}

#[test]
fn slow_cascade() {
    // Defects on this ladder move one vertex per pass and need over 1,000 passes.
    let mut edges = vec![];
    for step in [1, 2] {
        edges.extend((0..4096 - step).map(|i| (i + step, i, 1. + i as f64 * 1e-4)));
    }
    let [raw, refined] = cuts(4096, &edges, 64);
    assert!(refined.0 > raw.0);
    let out = solve(json!({"task":"maxcut","n":4096,"edges":edges,"shots":1})).unwrap();
    assert!(out["proof"].is_object());
}

#[test]
fn proven_cuts() {
    let mut state = 8227u64;
    let mut draw = move |k: usize| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (state >> 33) as usize % k
    };
    for case in 0..240 {
        // Small integers times a power of two, with zeros and parallel edges.
        let n = 2 + case % 11;
        let unit = 2f64.powi([0, -300, 300][case / 11 % 3]);
        let edges: Vec<Edge> = (0..draw(4 * n))
            .map(|_| {
                let u = draw(n);
                let v = (u + 1 + draw(n - 1)) % n;
                (u, v, (draw(9) as f64 - 4.) * unit)
            })
            .collect();
        // One sample is often not the largest cut, even after refinement.
        let mut req = json!({"task":"maxcut","n":n,"edges":edges,"shots":1,"seed":case});
        let out = solve(req.clone()).unwrap();
        let x: Vec<u64> = serde_json::from_value(out["answer"].clone()).unwrap();
        let largest = (0..1u64 << n)
            .map(|s| value(&edges, &(0..n).map(|v| (s >> v) & 1).collect::<Vec<_>>()))
            .fold(f64::NEG_INFINITY, f64::max);
        assert_eq!(value(&edges, &x), largest);
        assert_eq!(out["best"], largest);
        let mut order: Vec<usize> =
            serde_json::from_value(out["proof"]["elimination_order"].clone()).unwrap();
        order.sort();
        assert!(order.into_iter().eq(0..n));
        req["refine"] = json!(false);
        assert!(solve(req).unwrap()["proof"].is_null());
    }
}

#[test]
fn out_of_reach() {
    let proof = |n: usize, edges: &[Edge]| {
        solve(json!({"task":"maxcut","n":n,"edges":edges,"shots":1})).unwrap()["proof"].clone()
    };
    let clique = |n: usize| -> Vec<Edge> {
        (0..n)
            .flat_map(|i| (0..i).map(move |j| (i, j, 1.)))
            .collect()
    };
    assert!(proof(23, &clique(23)).is_object());
    assert!(proof(24, &clique(24)).is_null());
    // Each half is within reach, but the tables of both exceed the memory limit.
    let mut edges = clique(23);
    edges.extend(clique(23).iter().map(|e| (e.0 + 23, e.1 + 23, e.2)));
    assert!(proof(46, &edges).is_null());
    // Exact sums with a weight of one take up to 128 bits, or just more than that.
    for (count, power, fits) in [(3, 73, true), (4, 73, false), (1, 74, false)] {
        let mut edges = vec![(0, 1, 1.)];
        edges.extend((1..=count).map(|i| (i, i + 1, 2f64.powi(power))));
        assert_eq!(proof(count + 2, &edges).is_object(), fits);
    }
    // Small tables, but thousands of them meet at one vertex of the clique.
    let mut edges = clique(20);
    edges.extend((20..4096).flat_map(|i| (0..3).map(move |j| (i, (i * (j + 1) + j) % 20, 1.))));
    assert!(proof(4096, &edges).is_null());
    for n in [1, 4096] {
        assert!(proof(n, &[]).is_object());
    }
}
