# FAQE

Run eleven workloads on a laptop. Six compare classical solvers with archived quantum experiments. Five simulate quantum algorithms with [different levels of experimental evidence](docs/DISCOVERY.md). The Python API, JSON CLI and local MCP server use the same solvers. No quantum credentials, paid jobs or network service are required.

## Install

Use Python 3.11–3.13 on Linux or macOS. Source builds require Cargo and a recent Rust toolchain. The platform wheels include the compiled Python extension.

```sh
git clone https://github.com/mikkokotila/faqe.git
cd faqe
python3 -m venv .venv
source .venv/bin/activate
python -m pip install '.[agent]'
faqe example
```

For a prebuilt wheel use the matching `faqe-wheel` artifact from [Verify FAQE](https://github.com/mikkokotila/faqe/actions/workflows/test.yml). Install it with `python -m pip install './<wheel-filename>[agent]'`. Omit `[agent]` if you only need Python and the CLI. After installation all eleven examples run offline, including a fresh 6-31G calculation for nitrogen.

## Python API

```python
import faqe

request = faqe.catalog()["examples"]["maxcut"]
result = faqe.solve(request)
assert result["best"] == 6
print(faqe.example("spin"))
print(faqe.benchmark("maxcut"))
```

Use zero-based indices. A graph answer lists partition bits for MaxCut or selected vertex indices for an independent set. Knapsack uses resource rows and item columns. Its answer contains one bit per item. These three optimizers are heuristics. Spin returns the magnetization curve for the periodic transverse-field Ising quench. Nitrogen returns a selected CI energy in hartree. The circuit solver returns counts with bit zero on the right. See [methods and limits](docs/METHODS.md).

## Agent interface

Run `faqe-mcp` over standard input and output. For Codex, register the executable in the activated environment.

```sh
codex mcp add faqe -- "$(command -v faqe-mcp)"
```

The four tools are `catalog()`, `example(task)`, `solve(request)` and `benchmark(task, width=None, backend="auto")`. Start with `catalog` for JSON Schema and valid examples. A benchmark can fetch data, compile bundled kernels and run for a long time. Tools accept no shell commands, URLs or user file paths. The CLI writes JSON to stdout.

```sh
faqe catalog
echo '{"task":"maxcut","n":3,"edges":[[0,1,1],[1,2,2]],"seed":7}' | faqe solve
faqe example nitrogen
faqe benchmark rcs --width 12
```

## Run the five discovery benchmarks

```sh
faqe benchmark discovery
faqe example polynomial_learning
echo '{"task":"backtracking","n":2,"clauses":[[1,2],[-1]]}' | faqe solve
```

Use `faqe.benchmark("discovery")` or the same MCP call for the suite. Individual names are `backtracking`, `polynomial_learning`, `simon`, `amplitude_estimation` and `group_testing`. Two replays use measured hardware distributions, two compare restricted cases with published rates and one has a simulation reference only. Read `evidence` and `scope` with each score. The simulations can cost more than directly solving the same inputs classically.

## Reproduce the comparisons

`faqe benchmark all` runs the six comparisons below and the five discovery benchmarks. To run one, use its task name. [Measured results and modeled costs](docs/COMPARISON.md) describe the differences in objectives and budgets. The command reports elapsed time for the entire replay, including references and downloads. It does not report a QPU bill.

| Task | Archive run | Inputs |
|---|---|---|
| `maxcut` | 40 graphs, 5 × 4,096 candidates per graph | Bundled |
| `independent_set` | 582,563 nonempty king lattices, one proposal each | 45 verified KAIST files, 704 MB |
| `knapsack` | 12 instances, 5 × 1,000 candidates per instance | Bundled |
| `spin` | 38 time points on 32 sites | Quantinuum H2 |
| `nitrogen` | 24 bond lengths with fixed archived orbitals | IBM hybrid SQD and FCI |
| `rcs` | 60 circuits, 12 through 32 qubits, 100 draws each | Quantinuum H2 |

The first run downloads missing inputs to `~/.cache/faqe` or `FAQE_CACHE` and verifies SHA-256. Reruns can use that cache offline. See [data provenance](src/faqe/data/NOTICE.md). A local Rust compiler additionally enables the standalone MaxCut and lattice archive programs. Apple Silicon with Xcode command line tools enables Metal at 24–32 qubits. NumPy is the portable fallback and may take hours at large widths. Use `--backend numpy` to force it. The optional Apple-only `--backend statevector` replays the older full-state control, which requires over 16 GiB of available GPU memory at 32 qubits.

## Verification

```sh
python -m pip install '.[agent,test]'
python -m pytest -q
milfoil verification/bounds.json
```

The test suite uses Rust for the kernel contracts and C++17 for the standalone batch routing test. CI runs Kani separately. Milfoil is optional and checks 36 arithmetic side conditions. The [exact sampler tests](tests/test_exact.py) compare small cases with independent state vectors and check the joint law of ordered draws.

## Adding an algorithm

All eleven tasks have [kernel contracts](docs/algorithms) and independent oracles. See the [release comparison](docs/MIGRATION.md) for the nine migrations and their proof boundaries. The [engineering standard](docs/ADDING_ALGORITHMS.md) requires a mathematical specification, a portable Rust kernel and independent verification for every new algorithm. Benchmark evidence remains a separate requirement. The [five discovery solvers](docs/DISCOVERY.md#optimization-audit) are a worked example.

For the separate [experiment comparing exact application answers](verification/answers/README.md), run `python verification/answers/run.py` from the checkout with a C++17 compiler. The experimental kernels are outside the installed simulator.
