# FAQE

FAQE 0.3.2 runs eleven classical solvers in one Rust executable. The library, JSON CLI and MCP server share one implementation. The executable runs offline with no Python installation, compiler or quantum credentials. Benchmarks compare results with archived hardware observations where available. No live quantum jobs are submitted.

## Install

Download the matching `faqe-0.3.2-macos-15` (Apple Silicon) or `faqe-0.3.2-ubuntu-latest` (Linux x86-64) artifact from [Verify FAQE](https://github.com/Arithmology/Faqe/actions/workflows/test.yml). Unzip and run `chmod +x faqe faqe-mcp`. The `faqe` file alone includes the server. You can also build from the private repository with rustup and Cargo.

```sh
git clone https://github.com/Arithmology/Faqe.git
cd Faqe
cargo install --locked --path .
faqe example
```

## API

```rust
use serde_json::json;
fn main() -> anyhow::Result<()> {
    let result = faqe::solve(json!({"task":"maxcut","n":3,"edges":[[0,1,1],[1,2,2]]}))?;
    assert_eq!(result["best"], 3.0);
    Ok(())
}
```

`faqe::catalog()` returns the complete JSON request schema and examples. Use `faqe::example("spin")` for one offline example or `faqe::benchmark("spin", None, "auto")` for a comparison.

```sh
faqe catalog
echo '{"task":"maxcut","n":3,"edges":[[0,1,1],[1,2,2]],"seed":7}' | faqe solve
faqe example nitrogen
faqe benchmark discovery
faqe benchmark rcs --width 12
faqe benchmark all
```

MaxCut, independent set and knapsack are heuristics. Spin returns the magnetization curve after an Ising quench. Nitrogen computes a selected configuration interaction energy in hartree. RCS samples a clipped circuit distribution, with bit zero on the right. The discovery tasks are backtracking, polynomial learning, Simon, amplitude estimation and group testing. See the [algorithm contracts](docs/algorithms) and [evidence limits](docs/DISCOVERY.md).

## Agent interface

```sh
codex mcp add faqe -- faqe mcp
```

Both `faqe mcp` and `faqe-mcp` serve MCP over standard input and output. Start with `catalog()`, then use `solve(request)`, `example(task)` or `benchmark(task, width=None, backend="auto")`.

## Benchmarks

The spin, nitrogen, RCS and independent-set comparisons fetch checksum-pinned inputs on first use. Set `FAQE_CACHE` to change the default cache at `~/.cache/faqe`. The full KAIST data download is about 704 MB. Other benchmarks ship with the executable. See [data provenance](src/faqe/data/NOTICE.md).

RCS reads the original H2 QASM and computes every requested probability in Rust. Run `faqe benchmark rcs --width 12` for a quick check. Omit the width for all 60 circuits. The six archives total about 14 MB. The full run can take minutes on Apple Silicon and considerably longer on CPU alone. Both `auto` and `fresh` use fresh contraction. The former `score_replay` option has been removed.

For individual probabilities, use the [Rust interface](rust/circuits/archive.rs). The return value is the uncapped linear XEB weight. Divide by 2ⁿ for the probability.

```rust
let archive = faqe::rcs::Archive::load(12)?;
let mut circuit = archive.circuit(0)?;
let probability = circuit.score(42)? / 4096.0;
```

## Verification

Run `cargo test --release --locked`. The [standalone release audit](docs/STANDALONE.md) compares against the frozen Python package on macOS arm64 and Linux x86-64. [Engineering standard](docs/ADDING_ALGORITHMS.md) applies to every new algorithm.
