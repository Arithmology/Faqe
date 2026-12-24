# FAQE standalone audit

How a release is checked against the previous engine.

[README](../README.md) · [Documentation](README.md) · [Guide](guide.md) · [Reference](reference.md)

[0.2.4](https://github.com/Porismo/Faqe/tree/d010f2b2434515736edf937c1d6b72874dc4480c) is the independent executable reference. Production is a Cargo library, JSON CLI and MCP server. The old Python package is available at the pinned revision for verification. A Python caller can use the JSON or MCP interface.

## Reproduce

From the repository root with Rust, Git and Python 3.11–3.13 available, run the following in a fresh virtual environment. Linux also requires GNU time at `/usr/bin/time`. The full audit downloads the [pinned archives](../src/faqe/data/NOTICE.md) and can take tens of minutes.

```sh
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 VECLIB_MAXIMUM_THREADS=1
base=$(mktemp -d)
git archive d010f2b2434515736edf937c1d6b72874dc4480c | tar -xf - -C "$base"
python -m pip install "$base[agent,test]"
cargo build --release --locked
cargo build --release --locked --example rcs-audit
cargo test --release --locked
python -m pytest -q
python verification/fresh.py --quick
python verification/standalone.py --audit
python verification/claims.py
python verification/standalone.py
```

The [runner](../verification/standalone.py) measures five randomized pairs of separate processes for each of the eleven benchmarks and a fresh nitrogen example. The RCS entry isolates the sampler using identical score inputs in the verification executable. See below for the separate full contraction test. The comparison includes startup, input preparation, scoring, output and any compilation performed by the old CLI. Downloads are staged before measurement. The process measurements include user and system CPU time, elapsed time and peak resident memory. macOS reports peak bytes via wait4. On Linux, launching directly from the Python verifier can carry its pre-exec memory footprint into the reported peak. GNU time launches each command from a small process and reports its peak in KiB, converted to bytes. Both Linux timings include this wrapper. The peak is the highest reported process footprint and excludes the sum of simultaneous child processes. A higher median CPU time, elapsed time or peak RSS fails CI. Raw samples are retained in standalone.json. These ratios characterize the shipped commands and cannot be attributed solely to the kernels.

The reference loads some discovery hardware observations from upstream files. The Rust distribution uses the same generated inputs and measured aggregates, exported by [inputs.py](../verification/inputs.py). This reduces data preparation cost. The export contains no FAQE predictions. The Rust benchmark computes its local scores on every invocation. The frozen verifier independently recomputes comparison values. To regenerate discovery inputs and the schema, run `python verification/inputs.py` with that verifier installed.

## Acceptance

- Discrete outputs and ordered draws must match. MaxCut requests with `refine` set to false must match the 0.2.4 API. Refined answers must match the local search inside the 0.2.4 engine, which that API did not expose, unless elimination or annealing finds a larger cut. Independent sets and packings may differ from 0.2.4 only if they are better, and formulas only where 0.2.4 left them undecided. Compare numerical values with absolute tolerance 10⁻¹⁰ except for the archived chemistry solver, whose existing convergence target is 10⁻⁹ hartree. Require no increase in mean absolute error against archived full CI beyond 10⁻¹⁰ millihartree.
- The [checker](../verification/proof.py) must accept every answer to the discovery inputs and to random requests, except where the samples settle nothing. It must also accept the proofs for all 40 archived graphs, all 12 archived packings and 900 archived arrays, with the published or separately computed optimum.
- `faqe judge` must rule correctly on the answers of 0.2.4 to random and archived problems and on values above every answer, and the checker must confirm each verdict except `open`. It must also settle all 152 [published claims](claims.md).
- Check all 24 archived chemistry energies independently, all 60 H2 input streams and 6,000 selected words and scores. Monitor overall scores on 40 MaxCut graphs, 582,563 nonempty lattice arrays, 12 knapsack instances and 38 spin times.
- Compare all discovery inputs with the reference through the native server. The 22 Aria records use the 4,096-shot public API limit in this test and the full 8,200 shots in the rank, vote and histogram checks. Include custom circuits, the offline examples, invalid requests and the original test suite.
- Run the independent oracle and Kani checks on each shipped kernel. Their scope is defined in [the individual contracts](algorithms). These checks do not prove the entire binary, floating-point arithmetic, generated instructions or external libraries.

## Numerical changes

The archived N₂ replay keeps the original fixed orbitals and 160 strings per spin. The native solver builds sparse Slater–Condon rows connected to the reference, identifies spin-exchanged pairs and reuses the column and coefficient buffers across bonds. The Davidson iteration checks the residual in the full selected space.

Fresh N₂ solves generate 6-31G integrals and run restricted Hartree–Fock. A rotation within a degenerate orbital pair changes a truncated determinant ranking. Use a fixed Cartesian frame for occupied orbitals and diagonal axes for degenerate virtual pairs. Fresh solves use 208 strings per spin (43,264 configurations) instead of 160 (25,600). Compare fresh variational energies at the same bond and basis, and measure this larger case separately. Bitwise equality with PySCF is not expected.

## Fresh H2 contraction

The production benchmark takes the QASM from the original H2 archives. The published shot strings and probabilities supply only the hardware XEB comparator. The [archived callback streams](migration.md#circuit-scores) are independent test data. Only the audit executable has a replay mode. Timing a replay measures the sampler alone.

The quick check runs a published probability at each width, checks the CPU fallback on macOS, and completes 100 draws on the first circuit of each width through 20 qubits. For a full audit, run the following after building both targets and installing the frozen reference above. The [manual Linux workflow](../.github/workflows/rcs.yml) distributes the ten circuit indices across runners.

```sh
for i in 0 1 2 3 4 5 6 7 8 9; do
  python verification/fresh.py --index "$i" --paired --out fresh || exit 1
done
python verification/fresh.py --compare --out fresh
```

The [verifier](../verification/fresh.py) compares independent processes in randomized order, with the original 100 draws per circuit and the same seeds. For each width, compare the ten paired processes by median elapsed time, CPU time and peak RSS. Peak RSS excludes separately allocated GPU resources. The baseline is the complete 0.2.4 numerical contractor. Each case must reproduce all unique requests and the exact ordered draws from the same platform. The Python sampler also independently consumes the fresh weights. Each weight is checked to 10⁻¹⁰ through 20 qubits and 10⁻⁵ + 5 × 10⁻⁶ |weight| for the single-precision maps at 24–32 qubits. The published probability comparison allows a 10⁻⁸ floor for archive rounding. See the [RCS contract](algorithms/rcs.md) for storage bounds and evidence limits.

The Linux reference capture used two different OpenBLAS reduction orders. Repeating the original programs with [controlled arithmetic](https://github.com/Porismo/Faqe/actions/runs/50510212254) identified Haswell for zero-based indices 1–3 and SkylakeX for the other seven at 12 and 16 qubits. The Rust implementation reproduces those arithmetic orders on any x86-64 CPU without linking OpenBLAS. The verifier requests the matching Python kernel when available. On a host lacking AVX-512, it also records the native Python result and compares XEB on identical words. Every freshly computed weight, all archived draws and the Python decisions on the Rust weights must still agree. No reference score is used by the production library.

To isolate the 32-qubit optimization, build the release example `rcs-audit` from [FAQE 0.3.1](https://github.com/Porismo/Faqe/commit/dc435e16490b8c015add62106ddaaa4645e9223c) in a separate checkout. Replace `--paired` above with `--rust-baseline /path/to/old/rcs-audit` and use `--compare-32` for the final command. The Linux workflow offers the same option as `rust_baseline`. Both versions contract every circuit from QASM. Check all six widths against the archived streams, the Python sampler and each other. Gate median wall time, CPU time and peak RSS at 32 qubits.
