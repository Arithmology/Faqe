# Adding an algorithm to FAQE

Use this template for every solver. Record the decisions and measurements in the algorithm's protocol. For a step that does not apply, explain why. See [the original methods](METHODS.md) and [the discovery audit](DISCOVERY.md#optimization-audit).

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

1. Register a validated request, offline example and solve dispatch in [api.py](../src/faqe/api.py). Add its name to [benchmarks.py](../src/faqe/benchmarks.py). The CLI and MCP share this registry.
2. Implement the solver and an isolated benchmark with a documented protocol. For a discovery task, add the name to `DiscoveryTask`, the runner to `discovery_benchmarks.compare` and frozen quality checks to [verification/discovery.py](../verification/discovery.py). Include the metric, scope, reference method and evidence fields.
3. Add independent tests. Update [the paired runner](../verification/performance.py) for new output types. On a first implementation compare with a frozen, verified unoptimized version. Never replace a missing baseline with a copy of the optimized solver.
4. Build and install the wheel in a clean environment with the agent and test extras. Run pytest, all offline examples, the applicable benchmark replay and an MCP solve. Check the package version and any separately distributed integration.

CI checks registry agreement, wheel installation, examples, MCP, independent tests and the pinned discovery replay. Runtime thresholds depend on the machine. Keep raw paired measurements with the report.
