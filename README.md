# FAQE

FAQE gives researchers and engineers eleven classical solvers for running problems locally and comparing their results with published quantum experiments.

## Why FAQE?

How close can a laptop get to a result measured on quantum hardware? FAQE runs a classical method locally and scores it against archived results. You can test your own inputs offline without a quantum SDK, credentials or hardware access.

FAQE never submits a quantum job. Each benchmark measures a specific outcome, such as cut weight or energy error. Some comparisons cover only a published special case, and backtracking has no matching hardware result. See the [evidence limits](docs/DISCOVERY.md).

## Example

Find a cut in a three-vertex path with edge weights 1 and 2.

```console
$ echo '{"task":"maxcut","n":3,"edges":[[0,1,1],[1,2,2]],"seed":7}' | faqe solve
{"answer":[1,0,1],"best":3.0,"mode":"solve","proof":{"elimination_order":[0,1,2]},"task":"maxcut"}
```

The middle vertex is on one side and both endpoints are on the other. Both edges cross the cut, so their weights add up to 3. The proof shows that no cut weighs more, and [anyone can check it](#check-an-answer) without FAQE.

## Status

FAQE **0.3.5** is pre-1.0 and actively maintained by [Mikko Kotila](https://github.com/mikkokotila) at [Arithmology](https://github.com/Arithmology). [Continuous integration](https://github.com/Arithmology/Faqe/actions/workflows/test.yml) tests macOS 15 on Apple Silicon and Ubuntu Linux on x86-64. See the [changelog by commit](https://github.com/Arithmology/Faqe/commits/main/) and [release verification procedure](docs/STANDALONE.md).

## Install

Both options require access to this private repository.

### Prebuilt binaries

Open a successful `main` run of [Verify FAQE](https://github.com/Arithmology/Faqe/actions/workflows/test.yml). Download `faqe-0.3.5-macos-15` for Apple Silicon or `faqe-0.3.5-ubuntu-latest` for Linux x86-64. Extract the ZIP and run these commands from the extracted directory.

```sh
mkdir -p "$HOME/.local/bin"
install -m 755 faqe faqe-mcp "$HOME/.local/bin/"
export PATH="$HOME/.local/bin:$PATH"
```

Keep `$HOME/.local/bin` on your shell’s path for future sessions. The binaries run without Python, Rust or quantum credentials.

### From source

Install Git, [rustup](https://rustup.rs/) and a system linker. The repository pins [Rust 1.100.0](rust-toolchain.toml).

```sh
git clone https://github.com/Arithmology/Faqe.git
cd Faqe
cargo install --locked --path .
```

## Quickstart

```sh
faqe example maxcut
```

This runs a built-in four-vertex problem offline. Look for `"best":6.0` in the JSON output. Run `faqe example` to try all eleven tasks.

## Usage

| Task names | Result |
| --- | --- |
| `maxcut`, `independent_set`, `knapsack` | A solution and its score, with a proof that none is better when the problem is within reach. |
| `spin` | Magnetization over time after an Ising quench, with an error bound. |
| `nitrogen` | Selected configuration interaction energy of N₂ in hartree. |
| `rcs` | Counts from a clipped random-circuit distribution, with bit zero on the right. |
| `backtracking`, `polynomial_learning`, `simon` | An assignment that satisfies every clause or the status `none`, Boolean polynomial terms, or a period estimate. |
| `amplitude_estimation`, `group_testing` | An estimate with its probability distribution and an error bound, or detected items with a completion flag. |

Run `faqe catalog` for the JSON schema and a request for each task. Save one request as `request.json` and pass it to `faqe solve < request.json`. See the [request schema](rust/catalog.json) for field names and defaults and the [algorithm documentation](docs/algorithms) for guarantees and verification.

MaxCut improves every sampled cut by flipping single vertices, then searches for the largest cut exactly. Set `"refine": false` in the request to get raw samples, which is what the hardware benchmark compares.

### Check an answer

For nine of the eleven tasks nobody has to trust FAQE. The [checker](verification/proof.py) confirms an answer from the request alone. It needs only Python and runs no FAQE code.

```sh
faqe solve < request.json > answer.json
python verification/proof.py request.json answer.json
```

It prints `Proven. No cut weighs more than 3.0.` for the example above. If anything is wrong, it says what and exits with an error.

| Task | What the checker confirms |
| --- | --- |
| `maxcut` | No cut weighs more. |
| `independent_set` | No independent set is larger. |
| `knapsack` | No packing is worth more. |
| `backtracking` | The assignment satisfies every clause, or no assignment does. |
| `polynomial_learning` | The polynomial gives the whole table. |
| `simon` | The table has this period and no other. |
| `group_testing` | These items are positive and no others. |
| `spin` | No value is off by more than `error_bound`. |
| `amplitude_estimation` | The estimate is within `error_bound` of the exact probability. |

It cannot check `nitrogen`, which would take the whole wavefunction, or `rcs`, whose answer is a random sample.

The first three tasks return a `proof`: an order for removing the vertices one at a time, or a price for each resource. It lets the checker repeat the exact search quickly. A wrong proof cannot make a wrong answer pass.

`proof` is null when the exact search would take too much time or memory, and for MaxCut with `"refine": false`. A better answer may then exist. In our tests every random graph with three edges per vertex got a proof up to 100 vertices, as did every one with about nine edges per vertex up to 40. Larger graphs get one if they are sparse enough, such as a path or a narrow grid. Every random knapsack got one up to 150 items with one or two resources, and up to 40 items with five.

### Benchmarks

```sh
faqe benchmark maxcut
faqe benchmark discovery
faqe benchmark rcs --width 12
faqe benchmark all
```

`discovery` runs `backtracking`, `polynomial_learning`, `simon`, `amplitude_estimation` and `group_testing`. Compare `local` with `hardware` using the reported `metric`. For MaxCut, higher is better. For energy error, lower is better. A null hardware value means there is no matching observation.

MaxCut, knapsack and discovery ship with the executable. Spin, nitrogen, random circuit sampling (RCS) and independent set download checksum-verified inputs on first use. Set `FAQE_CACHE` to override `~/.cache/faqe`. The full KAIST download for independent set is about 704 MB.

RCS computes probabilities from the original H2 gate programs. Both `--backend auto` and `--backend fresh` do this. Omit `--width` to run all 60 circuits across six archives totaling about 14 MB. A full run can take minutes on Apple Silicon and considerably longer on CPU alone.

### Rust library

```rust
use serde_json::json;

fn main() -> anyhow::Result<()> {
    let result = faqe::solve(json!({"task":"maxcut","n":3,"edges":[[0,1,1],[1,2,2]]}))?;
    assert_eq!(result["best"], 3.0);
    Ok(())
}
```

The [Rust API](rust/lib.rs) also exposes `faqe::catalog()`, `faqe::example("spin")` and `faqe::benchmark("spin", None, "auto")`.

For an individual [H2 circuit](rust/circuits/archive.rs), `score` returns the uncapped linear XEB weight. Divide by 2ⁿ to recover the probability.

```rust
let archive = faqe::rcs::Archive::load(12)?;
let mut circuit = archive.circuit(0)?;
let probability = circuit.score(42)? / 4096.0;
```

### MCP server

```sh
codex mcp add faqe -- faqe mcp
```

Both `faqe mcp` and `faqe-mcp` serve the Model Context Protocol over standard input and output. Use `catalog()`, `solve(request)`, `example(task)` or `benchmark(task, width=None, backend="auto")`.

## Help

Use [GitHub Issues](https://github.com/Arithmology/Faqe/issues) for questions and bugs. For a bug, include `faqe --version`, your platform, a minimal input and the expected and actual results. Report security issues privately to [Mikko Kotila](https://github.com/mikkokotila) through your existing project contact channel.

## Contributing

Contributions are welcome by pull request. Run `cargo test --release --locked` before submitting. For solver changes, follow the [algorithm contribution guide](docs/ADDING_ALGORITHMS.md) and [pull request checklist](.github/pull_request_template.md).

## License

This repository declares no software license for FAQE. Contact the maintainer for permission to reuse or redistribute the software. The [benchmark data notices](src/faqe/data/NOTICE.md) list the separate terms for each source.

## How to cite

> Arithmology. (2026). *FAQE* (Version 0.3.2) [Computer software]. [GitHub](https://github.com/Arithmology/Faqe/tree/b20be421a8c4f3cece6530e970d288e6fbaf8c46).

For reproducibility, include the commit, task, input and seed where applicable. When reporting a hardware comparison, also cite the [original experiment](src/faqe/data/NOTICE.md).
