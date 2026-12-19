# Standalone release audit

[0.2.4](https://github.com/mikkokotila/faqe/tree/d010f2b2434515736edf937c1d6b72874dc4480c) is the independent executable reference. Production is a Cargo library, JSON CLI and MCP server. The old Python package is available at the pinned revision for verification. A Python caller can use the JSON or MCP interface.

## Reproduce

From the repository root with Rust, Git and Python 3.11–3.13 available, run the following in a fresh virtual environment. Linux also requires GNU time at `/usr/bin/time`. The full audit downloads the [pinned archives](../src/faqe/data/NOTICE.md) and can take tens of minutes.

```sh
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 VECLIB_MAXIMUM_THREADS=1
base=$(mktemp -d)
git archive d010f2b2434515736edf937c1d6b72874dc4480c | tar -xf - -C "$base"
python -m pip install "$base[agent,test]"
cargo build --release --locked
cargo test --release --locked
python -m pytest -q
python verification/standalone.py --audit
python verification/standalone.py
```

The [runner](../verification/standalone.py) measures five randomized pairs of separate processes for each of the eleven benchmarks and a fresh nitrogen example. The comparison includes startup, input preparation, scoring, output and any compilation performed by the old CLI. Downloads are staged before measurement. The process measurements include user and system CPU time, elapsed time and peak resident memory. macOS reports peak bytes via wait4. On Linux, launching directly from the Python verifier can carry its pre-exec memory footprint into the reported peak. GNU time launches each command from a small process and reports its peak in KiB, converted to bytes. Both Linux timings include this wrapper. The peak is the highest reported process footprint and excludes the sum of simultaneous child processes. A higher median CPU time, elapsed time or peak RSS fails CI. Raw samples are retained in standalone.json. These ratios characterize the shipped commands and cannot be attributed solely to the kernels.

The reference loads some discovery hardware observations from upstream files. The Rust distribution uses the same generated inputs and measured aggregates, exported by [inputs.py](../verification/inputs.py). This reduces data preparation cost. The export contains no FAQE predictions. The Rust benchmark computes its local scores on every invocation. The frozen verifier independently recomputes comparison values. To regenerate discovery inputs and the schema, run `python verification/inputs.py` with that verifier installed.

## Acceptance

- Discrete outputs and ordered draws must match. Compare numerical values with absolute tolerance 10⁻¹⁰ except for the archived chemistry solver, whose existing convergence target is 10⁻⁹ hartree. Require no increase in mean absolute error against archived full CI beyond 10⁻¹⁰ millihartree.
- Check all 24 archived chemistry energies independently, all 60 H2 input streams and 6,000 selected words and scores. Monitor overall scores on 40 MaxCut graphs, 582,563 nonempty lattice arrays, 12 knapsack instances and 38 spin times.
- Compare all discovery inputs with the reference through the native server. The 22 Aria records use the 4,096-shot public API limit in this test and the full 8,200 shots in the rank, vote and histogram checks. Include custom circuits, the offline examples, invalid requests and the original test suite.
- Run the independent oracle and Kani checks on each shipped kernel. Their scope is defined in [the individual contracts](algorithms). These checks do not prove the entire binary, floating-point arithmetic, generated instructions or external libraries.

## Numerical changes

The archived N₂ replay keeps the original fixed orbitals and 160 strings per spin. The native solver builds sparse Slater–Condon rows connected to the reference, identifies spin-exchanged pairs and reuses the column and coefficient buffers across bonds. The Davidson iteration checks the residual in the full selected space.

Fresh N₂ solves generate 6-31G integrals and run restricted Hartree–Fock. A rotation within a degenerate orbital pair changes a truncated determinant ranking. Use a fixed Cartesian frame for occupied orbitals and diagonal axes for degenerate virtual pairs. Fresh solves use 208 strings per spin (43,264 configurations) instead of 160 (25,600). Compare fresh variational energies at the same bond and basis, and measure this larger case separately. Bitwise equality with PySCF is not expected.

The [RCS protocol](MIGRATION.md#circuit-scores) replays exactly the score callbacks observed on each platform. The benchmark checks each requested word before consuming a score. A standalone solve uses the new circuit compiler and sampler. Exact integer phases, multiplicity sampling and demand-driven tensor contractions retain the declared cell limits. General circuits can still require exponential work. The native archive benchmark reports `score_replay` to distinguish it from a new numerical contraction.
