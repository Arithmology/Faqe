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
