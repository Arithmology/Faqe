//! Rule on an answer that someone else claims. See docs/guide.md#judge-a-claim.
use crate::{solve, Request};
use anyhow::{bail, ensure, Result};
use serde::Deserialize;
use serde_json::{json, Number, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    request: Value,
    claim: Claim,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Claim {
    answer: Option<Vec<i64>>,
    value: Option<Number>,
}

// What an answer is worth, or the rule it breaks.
fn worth(request: &Request, answer: &[i64]) -> Result<Number, String> {
    let binary = |n| answer.len() == n && answer.iter().all(|x| [0, 1].contains(x));
    match request {
        Request::MaxCut { n, edges, .. } => {
            if !binary(*n) {
                return Err("the answer must give every vertex side 0 or 1".into());
            }
            let crossing = edges.iter().filter(|e| answer[e.0] != answer[e.1]);
            let weight = crossing.fold(0., |sum, e| sum + e.2);
            Ok(Number::from_f64(weight).expect("a sum of accepted weights is finite"))
        }
        Request::IndependentSet { n, edges, .. } => {
            let mut chosen = vec![false; *n];
            for &v in answer {
                match usize::try_from(v).ok().and_then(|v| chosen.get_mut(v)) {
                    Some(x) if !*x => *x = true,
                    _ => return Err(format!("the answer must list different numbers below {n}")),
                }
            }
            match edges.iter().find(|e| chosen[e.0] && chosen[e.1]) {
                Some((u, v)) => Err(format!("an edge joins vertices {u} and {v}")),
                None => Ok(answer.len().into()),
            }
        }
        Request::Knapsack {
            values,
            weights,
            capacity,
            ..
        } => {
            if !binary(values.len()) {
                return Err("the answer must take every item 0 or 1 times".into());
            }
            let sum = |amounts: &[u64]| -> u64 {
                let taken = amounts.iter().zip(answer).filter(|(_, &x)| x == 1);
                taken.map(|(a, _)| a).sum()
            };
            match weights.iter().zip(capacity).position(|(w, &c)| sum(w) > c) {
                Some(i) => Err(format!("the items do not fit into resource {i}")),
                None => Ok(sum(values).into()),
            }
        }
        _ => unreachable!("judge accepts no other task"),
    }
}

/// Rule on `{"request": …, "claim": {"answer": …, "value": …}}`, where either half of the claim
/// may be missing. FAQE solves the request without looking at the claim, then compares.
pub fn judge(case: Value) -> Result<Value> {
    let Case { request, claim } = serde_json::from_value(case)?;
    let rules: Request = serde_json::from_value(request.clone())?;
    // Weights are rounded when they are added, and differently in another order.
    let slack = match &rules {
        Request::MaxCut { edges, .. } => 1e-9 * edges.iter().map(|e| e.2.abs()).sum::<f64>(),
        Request::IndependentSet { .. } | Request::Knapsack { .. } => 0.,
        _ => bail!("only claims on maxcut, independent_set and knapsack can be judged"),
    };
    let checkable = claim.answer.is_some();
    ensure!(
        checkable || claim.value.is_some(),
        "a claim needs an answer, a value or both"
    );
    // This also rejects an invalid request.
    let mut out = solve(request)?;
    let best = out["best"].take();
    let behind = |x: &Number| best.as_f64().zip(x.as_f64()).map_or(0., |(b, x)| b - x);

    let found = claim.answer.map(|x| worth(&rules, &x)).transpose();
    let value = found.and_then(|found| match (found, &claim.value) {
        (Some(x), Some(y)) if (behind(&x) - behind(y)).abs() > slack => {
            Err(format!("the answer is worth {x}, not {y}"))
        }
        (found, stated) => Ok(stated.clone().or(found)),
    });
    let (claimed, verdict, reason) = match value {
        Err(rule) => (claim.value, "invalid", rule),
        Ok(claimed) => {
            let behind = claimed.as_ref().map_or(0., behind);
            let (verdict, reason) = if behind > slack {
                ("beaten", format!("an answer worth {best} exists"))
            } else if out["proof"].is_null() {
                let reason = "no better answer was found, but none is ruled out";
                ("open", reason.into())
            } else {
                let possible = behind >= -slack;
                ensure!(
                    possible || !checkable,
                    "the claim beats an answer that FAQE proved best"
                );
                let verdict = ["impossible", "best_possible"][usize::from(possible)];
                (verdict, format!("no answer is worth more than {best}"))
            };
            (claimed, verdict, reason)
        }
    };
    Ok(json!({
        "task": out["task"].take(),
        "mode": "judge",
        "claimed": claimed,
        "verdict": verdict,
        "reason": reason,
        "best": best,
        "answer": out["answer"].take(),
        "proof": out["proof"].take(),
    }))
}
