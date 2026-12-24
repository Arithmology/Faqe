# FAQE adding algorithms

The standard every solver meets, and the files a new one brings.

[README](../README.md) · [Documentation](README.md) · [Guide](guide.md) · [Reference](reference.md)

This is the engineering standard for every new FAQE algorithm. Ship all three deliverables under the same name as the public task. Keep the existing benchmark protocol as an independent release requirement. See [the original methods](methods.md) and [the discovery audit](discovery.md#optimization-audit).

## Required deliverables

1. **Mathematical specification** in `docs/algorithms/<task>.md`. Use the headings `Inputs`, `Guarantees`, `Invariant`, `Termination`, `Storage` and `Evidence` at level two. State preconditions, precise postconditions, tie handling, invalid inputs, numerical tolerances and exclusions. For each loop or recursion, give a decreasing measure and a bound.
2. **Portable Rust implementation** in `src/faqe/native/kernels/<task>.rs`. Import it from the shipped backend. Forbid unsafe code, use fixed-capacity, allocation-free storage in the kernel and document all byte bounds separately from input, output and preparation. Validate at the boundary. Keep verification and reference computations out of the release path. Test on Apple Silicon and Linux x86-64.
3. **Independent verification** in `verification/contracts/<task>.rs`. Use a `#![no_std]` harness that imports the production module by path. Provide a `#[test]` named `oracle` that compares with an independent implementation. Machine-check the promised properties with [Kani](https://model-checking.github.io/kani/tutorial-first-steps.html) wherever feasible. At minimum prove a meaningful kernel invariant. For claims outside the model, document the gap and test independently. Keep [unwinding assertions](https://model-checking.github.io/kani/tutorial-loop-unwinding.html) enabled. State input bounds and proof limits explicitly.

Add the task to the [answer checker](../verification/proof.py) too. It confirms an answer from the request alone, with the Python standard library and no FAQE code. If that is impossible, say why in the specification. If answers can be better or worse, let [`faqe judge`](guide.md#judge-a-claim) rule on them as well.

See the [lattice repair](algorithms/independent_set.md) and [MaxCut](algorithms/maxcut.md) contracts. The [inventory check](../tests/test_contracts.py) covers every registered task. There are no legacy exceptions. Use the [Rust API](../rust/lib.rs) for in-process kernels. Keep JSON conversions separate from the allocation-free mathematics. CI builds the standalone executable and runs the oracles. A separate Linux job runs every proof file and rejects zero harnesses. Reviewers check that the mathematical claim, production dispatch and independent evidence agree.

Run locally from the checkout with the frozen Python verifier and its test extras. [Kani](https://model-checking.github.io/kani/install-guide.html) is needed only for verification. See the [nine-task replay](migration.md) for a paired release audit. The proofs concern Rust code under the modeled bounds. They do not certify generated machine code.

```sh
python -m pytest -q tests/test_contracts.py
cargo install --locked kani-verifier --version '=0.68.0'
kani setup
for file in verification/contracts/*.rs; do kani "$file" || exit 1; done
```

## 1. Freeze the question

- Name the observable, units, direction, precision, input promise, supported range and failure result. Separate sampling quality from solving the underlying application.
- Pin instances, held-out cases, seeds, trial budgets, decoding, weighting and tolerances before tuning. Keep the failures. Match postprocessing and preserve raw scores.
- Provide an independent small exact implementation and a direct classical method on identical inputs. Keep scoring, known answers and archive loading outside the solver.
- Identify the evidence for each comparison. Use `measured` for raw hardware observations, `special_case` for a narrower published result and `no_matching_hardware` with null hardware otherwise. Record the source, scope, device, runs and shots when available. Put download limits and hashes in `data/sources.json` and terms in `data/NOTICE.md`.

## 2. Derive and measure the computation

| Check | Evidence to record |
|---|---|
| Profile | Where time goes in input preparation, execution, output and scoring. Include dispatch, data movement, retries and rejected samples. |
| Factor | Derive the smallest state needed for the observable. Exploit independent components, symmetry, rank, support or a closed form. Name the assumptions. |
| Represent | Preserve compact source rules when available. Count dense input reads, coefficients, bit lengths and output size. State which costs can still grow exponentially. |
| Reuse | Define which inputs each intermediate depends on. Share identical work within the call. Count distinct builds on repeated, adversarial and maximum-size inputs. |
| Schedule | Stop at the last requested decision. Batch independent work only. Keep ordered samples and RNG consumption reproducible. Distinguish unique scores from repeated draws. |
| Bound | Cap scratch, caches and batches. Include retained state and any spill. Specify behavior at the limit. Test empty, dense, sparse, degenerate and invalid cases. |
| Verify | Check independent probabilities, witnesses or distributions, including ties. Replay fixed seeds against the previous version. Use Milfoil for applicable arithmetic bounds. State exactly what those checks cover. |
| Measure again | Compare the same inputs in randomized paired order at least five times. Report median solver and full replay time, separate peak allocation traces, per-case quality and regressions. Use native kernels only where profiles justify them. |

A faster simulator can still lose to a simple classical method. Record that comparison. Report CPU cost only with a defined unit and rate. A hardware cost needs a matching workload and a traceable billing basis.

## 3. Ship one interface

1. Register a validated request in [the Rust API](../rust/lib.rs), update [the schema and offline example](../rust/catalog.json) and expose the same task through the CLI and MCP server.
2. Add a comparison to [the benchmark runner](../rust/benchmark.rs) with the input manifest, device, units, metric, scope and evidence level. Keep hardware observations and control answers separate from the solver.
3. Extend the [paired audit](../verification/standalone.py) with a frozen independent reference, invalid inputs, numerical tolerances and performance and memory checks. Keep raw samples. See [the standalone release protocol](standalone.md).
4. Build both target binaries. Run the independent tests, proofs, offline examples and a real MCP solve. Verify that the program starts and runs without Python on PATH.
