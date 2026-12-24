#![forbid(unsafe_code)]
use faqe::{catalog, example, judge, solve, TASKS};
use serde_json::{json, Value};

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
fn published_cuts() {
    // Cuts found on IBM hardware, on graphs that are out of reach for a proof.
    let file: Value = serde_json::from_str(include_str!("reference/cuts.json")).unwrap();
    for graph in file["graphs"].as_array().unwrap() {
        let weighted = |e: &Value| json!([e[0], e[1], 1]);
        let edges: Vec<_> = graph["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(weighted)
            .collect();
        for seed in 0..4 {
            let req = json!({"task":"maxcut","n":graph["n"],"edges":edges,"shots":64,"seed":seed});
            let out = solve(req).unwrap();
            assert!(
                out["best"].as_f64() >= graph["cut"].as_f64(),
                "{} {seed}",
                graph["n"]
            );
            assert!(out["proof"].is_null());
        }
    }
}

fn numbers(mut state: u64) -> impl FnMut(usize) -> usize {
    move |k| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (state >> 33) as usize % k
    }
}
fn checked_order(out: &Value, kind: &str, n: usize) {
    let order = out["proof"][kind].clone();
    let mut order: Vec<usize> = serde_json::from_value(order).unwrap();
    order.sort();
    assert!(order.into_iter().eq(0..n));
}

#[test]
fn proven_cuts() {
    let mut draw = numbers(8227);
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
        checked_order(&out, "elimination_order", n);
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

#[test]
fn proven_sets() {
    let mut draw = numbers(117);
    for case in 0..300 {
        // Up to 12 vertices, from no edges to nearly all of them, with parallel edges.
        let n = 1 + case % 12;
        let edges: Vec<(usize, usize)> = (0..draw(4 * n) * usize::from(n > 1))
            .map(|_| {
                let u = draw(n);
                (u, (u + 1 + draw(n - 1)) % n)
            })
            .collect();
        let out = solve(json!({"task":"independent_set","n":n,"edges":edges,"seed":case})).unwrap();
        let independent = |s: usize| edges.iter().all(|&(u, v)| s >> u & s >> v & 1 == 0);
        let largest = (0..1usize << n)
            .filter(|&s| independent(s))
            .map(usize::count_ones)
            .max();
        let answer: Vec<usize> = serde_json::from_value(out["answer"].clone()).unwrap();
        assert!(answer.windows(2).all(|w| w[0] < w[1]));
        assert!(independent(answer.iter().map(|v| 1 << v).sum()));
        assert_eq!(Some(answer.len() as u32), largest);
        assert_eq!(out["best"], answer.len());
        checked_order(&out, "elimination_order", n);
    }
    // A set of every third vertex of a long path is maximal, but every second one is best.
    let path: Vec<_> = (1..4096).map(|v| (v - 1, v)).collect();
    let out = solve(json!({"task":"independent_set","n":4096,"edges":path})).unwrap();
    assert_eq!(out["best"], 2048);
}

// The size of a largest independent set of free vertices, by trying both choices for each.
fn plain_search(near: &[u64], free: u64) -> usize {
    if free == 0 {
        return 0;
    }
    let v = free.trailing_zeros() as usize;
    let rest = free & (free - 1);
    let with = 1 + plain_search(near, rest & !near[v]);
    if rest & near[v] == 0 {
        with
    } else {
        with.max(plain_search(near, rest))
    }
}
fn set_answer(n: usize, edges: &[(usize, usize)]) -> (Value, usize) {
    let out = solve(json!({"task":"independent_set","n":n,"edges":edges})).unwrap();
    let answer: Vec<usize> = serde_json::from_value(out["answer"].clone()).unwrap();
    assert!(answer.windows(2).all(|w| w[0] < w[1]) && answer.iter().all(|&v| v < n));
    let mut chosen = vec![false; n];
    answer.iter().for_each(|&v| chosen[v] = true);
    assert!(!edges.iter().any(|&(u, v)| chosen[u] && chosen[v]));
    assert_eq!(out["best"], answer.len());
    (out, answer.len())
}

#[test]
fn searched_sets() {
    let mut draw = numbers(5309);
    let mut searched = 0;
    for case in 0..240 {
        // From a third of all edges up to all of them, some of them twice.
        let (n, share) = (1 + draw(64), 7 + case % 15);
        let mut near = vec![0; n];
        let mut edges = vec![];
        for (u, v) in (0..n).flat_map(|u| (0..u).map(move |v| (u, v))) {
            if draw(21) < share {
                near[u] |= 1 << v;
                near[v] |= 1 << u;
                edges.extend([(v, u), (u, v)].iter().take(1 + draw(8) / 7));
            }
        }
        let (out, size) = set_answer(n, &edges);
        assert_eq!(size, plain_search(&near, u64::MAX >> (64 - n)));
        if out["proof"]["elimination_order"].is_null() {
            checked_order(&out, "search_order", n);
            searched += 1;
        }
    }
    assert!(searched > 120, "{searched}");
    // Two of the 120 pairs of 16 numbers are joined if they share none. A largest set has the
    // 15 pairs with one number.
    let pairs: Vec<_> = (0..16).flat_map(|a| (0..a).map(move |b| [a, b])).collect();
    let apart = |u: usize, v: usize| pairs[u].iter().all(|a| !pairs[v].contains(a));
    let all = |n: usize| (0..n).flat_map(|u| (0..u).map(move |v| (u, v)));
    let joined: Vec<_> = all(120).filter(|&(u, v)| apart(u, v)).collect();
    // A side of 4,000 vertices, each joined to all 25 on the other side.
    let sides: Vec<_> = (0..4000)
        .flat_map(|u| (4000..4025).map(move |v| (u, v)))
        .collect();
    // Separate cliques of 48 vertices, and one of 16.
    let cliques: Vec<_> = (0..4096usize)
        .flat_map(|u| (u / 48 * 48..u).map(move |v| (u, v)))
        .collect();
    for (n, edges, best) in [(120, joined, 15), (4025, sides, 4000), (4096, cliques, 86)] {
        let (out, size) = set_answer(n, &edges);
        assert_eq!(size, best);
        checked_order(&out, "search_order", n);
    }
    // Too large to settle. The answer is still independent, and no vertex can join it.
    let edges: Vec<_> = all(400).filter(|_| draw(10) == 0).collect();
    let (out, _) = set_answer(400, &edges);
    assert!(out["proof"].is_null());
    let answer: Vec<usize> = serde_json::from_value(out["answer"].clone()).unwrap();
    let near = |u, v| edges.contains(&(usize::max(u, v), usize::min(u, v)));
    assert!((0..400).all(|u| answer.iter().any(|&v| u == v || near(u, v))));
}

fn ruling(request: &Value, claim: Value) -> Value {
    let out = judge(json!({"request":request,"claim":claim})).unwrap();
    let own = solve(request.clone()).unwrap();
    // The claim does not change FAQE's own answer.
    for part in ["task", "best", "answer", "proof"] {
        assert_eq!(out[part], own[part]);
    }
    assert_eq!(out["mode"], "judge");
    assert!(out["reason"].as_str().is_some_and(|r| !r.is_empty()));
    out
}

#[test]
fn judged_claims() {
    let mut draw = numbers(31337);
    let mut count = std::collections::BTreeMap::new();
    for case in 0..600 {
        let n = 2 + draw(6);
        let edges: Vec<(usize, usize, usize)> = (0..draw(2 * n))
            .map(|_| {
                let u = draw(n);
                (u, (u + 1 + draw(n - 1)) % n, draw(5))
            })
            .collect();
        let amounts: Vec<Vec<usize>> = (0..3).map(|_| (0..n).map(|_| draw(9)).collect()).collect();
        let sum = |a: &[usize], x: &[usize]| a.iter().zip(x).map(|(a, x)| a * x).sum::<usize>();
        // What a choice of vertices or items is worth, if it is allowed.
        let worth = |x: &[usize]| match case % 3 {
            0 => Some(edges.iter().filter(|e| x[e.0] != x[e.1]).map(|e| e.2).sum()),
            1 => (!edges.iter().any(|e| x[e.0] + x[e.1] == 2)).then(|| x.iter().sum()),
            _ => amounts[1..]
                .iter()
                .all(|w| sum(w, x) <= 10)
                .then(|| sum(&amounts[0], x)),
        };
        let pairs: Vec<_> = edges.iter().map(|e| (e.0, e.1)).collect();
        let request = match case % 3 {
            0 => json!({"task":"maxcut","n":n,"edges":edges}),
            1 => json!({"task":"independent_set","n":n,"edges":pairs}),
            _ => {
                json!({"task":"knapsack","values":amounts[0],"weights":amounts[1..],"capacity":[10, 10]})
            }
        };
        let choice = |s: usize| (0..n).map(|v| s >> v & 1).collect::<Vec<_>>();
        let best: usize = (0..1 << n).filter_map(|s| worth(&choice(s))).max().unwrap();
        let x = choice(draw(1 << n));
        let answer = match case % 3 {
            1 => json!((0..n).filter(|&v| x[v] == 1).collect::<Vec<_>>()),
            _ => json!(x),
        };
        let stated = best + 1 - draw(3).min(best);
        let compared = |v: usize| match v.cmp(&best) {
            std::cmp::Ordering::Less => "beaten",
            std::cmp::Ordering::Equal => "best_possible",
            std::cmp::Ordering::Greater => "impossible",
        };
        for (claim, claimed, verdict) in [
            (json!({"value":stated}), Some(stated), compared(stated)),
            (
                json!({"answer":answer}),
                worth(&x),
                worth(&x).map_or("invalid", compared),
            ),
            (
                json!({"answer":answer,"value":stated}),
                Some(stated),
                if worth(&x) == Some(stated) {
                    compared(stated)
                } else {
                    "invalid"
                },
            ),
        ] {
            let out = ruling(&request, claim.clone());
            assert_eq!(out["verdict"], verdict, "{request} {claim}");
            assert_eq!(out["claimed"].as_f64(), claimed.map(|v| v as f64));
            *count.entry(verdict).or_insert(0) += 1;
        }
    }
    assert!(
        count.len() == 4 && count.values().all(|&c| c > 100),
        "{count:?}"
    );
}

#[test]
fn special_claims() {
    let path = json!({"task":"independent_set","n":3,"edges":[[0, 1], [1, 2]]});
    let pack = json!({"task":"knapsack","values":[5, 4],"weights":[[2, 3]],"capacity":[4]});
    let cut = json!({"task":"maxcut","n":3,"edges":[[0, 1, 0.1], [1, 2, 0.7]]});
    for (request, claim, reason) in [
        (
            &path,
            json!({"answer":[0, 1]}),
            "an edge joins vertices 0 and 1",
        ),
        (
            &path,
            json!({"answer":[0, 0]}),
            "the answer must list different numbers below 3",
        ),
        (
            &path,
            json!({"answer":[0, 3]}),
            "the answer must list different numbers below 3",
        ),
        (
            &path,
            json!({"answer":[-1]}),
            "the answer must list different numbers below 3",
        ),
        (
            &path,
            json!({"answer":[0],"value":2}),
            "the answer is worth 1, not 2",
        ),
        (
            &pack,
            json!({"answer":[1, 1]}),
            "the items do not fit into resource 0",
        ),
        (
            &pack,
            json!({"answer":[2, 0]}),
            "the answer must take every item 0 or 1 times",
        ),
        (
            &pack,
            json!({"answer":[1]}),
            "the answer must take every item 0 or 1 times",
        ),
        (
            &cut,
            json!({"answer":[1, -1, 1]}),
            "the answer must give every vertex side 0 or 1",
        ),
        (
            &cut,
            json!({"answer":[1, 0]}),
            "the answer must give every vertex side 0 or 1",
        ),
    ] {
        let out = ruling(request, claim);
        assert_eq!(
            (&out["verdict"], &out["reason"]),
            (&json!("invalid"), &json!(reason))
        );
    }
    // Binary64 numbers add up to 0.7999999999999999 here. A paper would say 0.8.
    for value in [0.8, 0.7999999999999999] {
        let out = ruling(&cut, json!({"answer":[1, 0, 1],"value":value}));
        assert_eq!(out["verdict"], "best_possible");
        assert_eq!(out["claimed"], value);
    }
    // Without an exact search nothing is ruled out, but a better answer still counts.
    let mut raw = cut.clone();
    raw["refine"] = json!(false);
    for (value, verdict) in [(0.7, "beaten"), (0.8, "open"), (0.9, "open")] {
        assert_eq!(ruling(&raw, json!({"value":value}))["verdict"], verdict);
    }
    let claim = json!({"value":1});
    for case in [
        json!(null),
        json!({}),
        json!({"request":path}),
        json!({"claim":claim}),
        json!({"request":path,"claim":{}}),
        json!({"request":path,"claim":{"answer":null}}),
        json!({"request":path,"claim":{"answers":[1]}}),
        json!({"request":path,"claim":{"answer":[0.5]}}),
        json!({"request":path,"claim":claim,"seed":1}),
        json!({"request":{"task":"independent_set","n":2,"edges":[[0, 2]]},"claim":{"answer":[0]}}),
        json!({"request":{"task":"maxcut","n":2,"edges":[[0, 2, 1]]},"claim":{"answer":[0, 1]}}),
        json!({"request":{"task":"knapsack","values":[1],"weights":[[1, 2]],"capacity":[1]},"claim":{"answer":[1]}}),
        json!({"request":{"task":"spin","times":[1]},"claim":claim}),
    ] {
        assert!(judge(case.clone()).is_err(), "accepted {case}");
    }
}

#[test]
fn proven_packings() {
    let mut draw = numbers(95123);
    let mut improved = 0;
    for case in 0..400 {
        // Up to ten items, some free, some worthless and some too large to fit at all.
        let (n, m) = (1 + case % 10, 1 + draw(4));
        let unit = [1, 1, 97, 1_000_000_000][case % 4];
        let mut amounts = |k: usize, low| -> Vec<u64> {
            (0..k).map(|_| (low + draw(12)) as u64 * unit).collect()
        };
        let values = amounts(n, 0);
        let weights: Vec<_> = (0..m).map(|_| amounts(n, 0)).collect();
        let capacity: Vec<_> = amounts(m, 1)
            .iter()
            .map(|c| c * (1 + n as u64 / 3))
            .collect();
        let mut req = json!({"task":"knapsack","values":values,"weights":weights,"capacity":capacity,"shots":1,"seed":case});
        let out = solve(req.clone()).unwrap();
        let sum = |s: usize, a: &[u64]| -> u64 {
            a.iter()
                .enumerate()
                .map(|(j, x)| x * (s >> j & 1) as u64)
                .sum()
        };
        let fits = |s: usize| weights.iter().zip(&capacity).all(|(w, &c)| sum(s, w) <= c);
        let most = (0..1usize << n)
            .filter(|&s| fits(s))
            .map(|s| sum(s, &values))
            .max()
            .unwrap();
        let answer: Vec<usize> = serde_json::from_value(out["answer"].clone()).unwrap();
        assert!(answer.len() == n && answer.iter().all(|&x| x <= 1));
        let chosen = answer.iter().enumerate().map(|(j, x)| x << j).sum();
        assert!(fits(chosen));
        assert_eq!(sum(chosen, &values), most);
        assert_eq!(out["best"], most);
        let prices: Vec<f64> = serde_json::from_value(out["proof"]["prices"].clone()).unwrap();
        assert!(prices.len() == m && prices.iter().all(|&p| p >= 0. && p.is_finite()));
        // One sample is often not a best packing.
        improved += usize::from(out["mean"].as_f64().unwrap() < most as f64);
        req["values"] = json!(vec![0; n]);
        assert_eq!(solve(req).unwrap()["best"], 0);
    }
    assert!(improved > 40);
    // Either item is a best packing, so the sample decides which one is returned.
    let answers: Vec<_> = (0..20)
        .map(|seed| {
            let req = json!({"task":"knapsack","values":[3,3],"weights":[[2,2]],"capacity":[3],"shots":1,"seed":seed});
            solve(req).unwrap()["answer"].clone()
        })
        .collect();
    for best in [json!([1, 0]), json!([0, 1])] {
        assert!(answers.contains(&best));
    }
}

#[test]
fn hard_packing() {
    // Value nearly follows cost in ten resources, so prices rule out very little.
    let mut draw = numbers(3);
    let weights: Vec<Vec<usize>> = (0..10)
        .map(|_| (0..80).map(|_| 1 + draw(1000)).collect())
        .collect();
    let values: Vec<usize> = (0..80)
        .map(|j| weights.iter().map(|w| w[j]).sum())
        .collect();
    let capacity: Vec<usize> = weights
        .iter()
        .map(|w| w.iter().sum::<usize>() / 2)
        .collect();
    let req = json!({"task":"knapsack","values":values,"weights":weights,"capacity":capacity});
    let out = solve(req).unwrap();
    assert!(out["proof"].is_null());
    // The answer is still a packing, and at least as good as the best sample.
    let answer: Vec<usize> = serde_json::from_value(out["answer"].clone()).unwrap();
    let sum = |a: &[usize]| a.iter().zip(&answer).map(|(a, x)| a * x).sum::<usize>();
    assert!(weights.iter().zip(&capacity).all(|(w, &c)| sum(w) <= c));
    assert_eq!(out["best"], sum(&values));
    assert!(out["best"].as_f64() >= out["mean"].as_f64());
}

#[test]
fn settled_formulas() {
    let mut draw = numbers(741);
    let mut count = [0; 2];
    for case in 0..400 {
        // The walk alone misses many solutions at such a low precision.
        let n = 1 + case % 12;
        let clauses: Vec<Vec<i64>> = (0..draw(5 * n + 1))
            .map(|_| {
                (0..1 + draw(3))
                    .map(|_| (1 + draw(n)) as i64 * [1, -1][draw(2)])
                    .collect()
            })
            .collect();
        let works = |x: u64| {
            clauses.iter().all(|clause| {
                clause
                    .iter()
                    .any(|&v| (x >> (v.abs() - 1) & 1 == 1) == (v > 0))
            })
        };
        let req = json!({"task":"backtracking","n":n,"clauses":clauses,"bits":1 + case % 2});
        let out = solve(req).unwrap();
        let solvable = (0..1 << n).any(works);
        count[usize::from(solvable)] += 1;
        assert_eq!(out["status"], if solvable { "found" } else { "none" });
        match out["assignment"].as_u64() {
            Some(x) => assert!(x < 1 << n && works(x)),
            None => assert!(!solvable),
        }
    }
    assert!(count.iter().all(|&c| c > 50), "{count:?}");
    let out = solve(json!({"task":"backtracking","n":3,"clauses":[[]]})).unwrap();
    assert_eq!(out["status"], "none");
    // Only all false works here, and the walk alone misses it.
    let clauses = json!([[-5], [-3], [-4], [-1, 5], [-2, 1]]);
    let out = solve(json!({"task":"backtracking","n":5,"clauses":clauses,"bits":2})).unwrap();
    assert_eq!(out["assignment"], 0);
}

#[test]
fn estimate_error() {
    // The estimate is furthest off where it changes from one value to the next. Halve the
    // range between two neighbors until it closes on that point.
    let mut draw = numbers(411);
    let mut closest = 0f64;
    for bits in 1..=12 {
        let last = (1 << (bits - 1)) - 1;
        // The two end values behave differently from the rest.
        let mut pairs = vec![0, last];
        pairs.extend((0..60).map(|_| draw(last + 1)));
        for k in pairs {
            let (mut low, mut high) = (k as f64, (k + 1) as f64);
            for _ in 0..50 {
                let t = (low + high) / 2.;
                let (sin, cos) = (t * std::f64::consts::PI / f64::from(1 << bits)).sin_cos();
                let out = solve(json!({"task":"amplitude_estimation","amplitudes":[cos, sin],"good":[1],"bits":bits})).unwrap();
                let estimate = out["estimate"].as_f64().unwrap();
                let bound = out["error_bound"].as_f64().unwrap();
                let error = (estimate - sin * sin).abs();
                assert!(error <= bound, "{error} exceeds {bound}");
                closest = closest.max(error / bound);
                *(if estimate < sin * sin {
                    &mut low
                } else {
                    &mut high
                }) = t;
            }
        }
    }
    assert!(closest > 0.9999);
}
