# FAQE

FAQE 0.3.0 runs eleven classical solvers in one Rust executable. The library, JSON CLI and MCP server share one implementation. The executable runs offline with no Python installation, compiler or quantum credentials. Benchmarks compare results with archived hardware observations where available. No live quantum jobs are submitted.

## Install

Download the matching `faqe-0.3.0-macos-15` (Apple Silicon) or `faqe-0.3.0-ubuntu-latest` (Linux x86-64) artifact from [Verify FAQE](https://github.com/mikkokotila/faqe/actions/workflows/test.yml). Unzip and run `chmod +x faqe faqe-mcp`. The `faqe` file alone includes the server. You can also build from the private repository with rustup and Cargo.

```sh
git clone https://github.com/mikkokotila/faqe.git
cd faqe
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

The spin, nitrogen and independent-set comparisons fetch checksum-pinned inputs on first use. Set `FAQE_CACHE` to change the default cache at `~/.cache/faqe`. The full KAIST data download is about 704 MB. Other benchmarks ship with the executable. See [data provenance](src/faqe/data/NOTICE.md).

The RCS benchmark reproduces the sampler on previously computed, platform-specific numerical scores. Its timing excludes contraction. User-supplied circuits run through the Rust circuit solver. For fresh H2 archive contractions, the [separate capture workflow](.github/workflows/rcs.yml) uses the frozen reference. The legacy NumPy and Metal archive backends are outside the Rust executable.

## Verification

Run `cargo test --release --locked`. The [standalone release audit](docs/STANDALONE.md) compares against the frozen Python package on macOS arm64 and Linux x86-64. [Engineering standard](docs/ADDING_ALGORITHMS.md) applies to every new algorithm.
