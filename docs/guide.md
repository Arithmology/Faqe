# FAQE guide

Install a binary, solve your own input, read a benchmark and use the library or the MCP server.

[README](../README.md) · [Documentation](README.md) · [Guide](guide.md) · [Reference](reference.md)

## Find a task

| To | See |
| --- | --- |
| Install without Rust | [Install a prebuilt binary](#install-a-prebuilt-binary) |
| Solve your own problem | [Solve your own input](#solve-your-own-input) |
| Know what an answer promises | [What each task returns](#what-each-task-returns) |
| Check that no cut is larger | [Check a MaxCut proof](#check-a-maxcut-proof) |
| Compare with quantum hardware | [Read a benchmark](#read-a-benchmark) |
| Call FAQE from Rust | [Rust library](#rust-library) |
| Give FAQE to an agent | [MCP server](#mcp-server) |

## Install a prebuilt binary

Open a successful `main` run of [Verify FAQE](https://github.com/Porismo/Faqe/actions/workflows/test.yml), which needs a GitHub sign-in to download from. Take `faqe-0.3.4-macos-15` for Apple silicon or `faqe-0.3.4-ubuntu-latest` for Linux on x86-64. Extract the ZIP and run these commands from the extracted directory.

```sh
mkdir -p "$HOME/.local/bin"
install -m 755 faqe faqe-mcp "$HOME/.local/bin/"
export PATH="$HOME/.local/bin:$PATH"
```

Keep `$HOME/.local/bin` on your shell's path for later sessions. The binaries run without Python, Rust or quantum credentials.

## Solve your own input

A request is one JSON object with a `task` and its fields. Find a cut in a path of three vertices whose edges weigh 1 and 2.

```console
$ echo '{"task":"maxcut","n":3,"edges":[[0,1,1],[1,2,2]],"seed":7}' | faqe solve
{"answer":[1,0,1],"best":3.0,"mode":"solve","proof":{"elimination_order":[0,1,2]},"task":"maxcut"}
```

The middle vertex is on one side and both ends are on the other. Both edges cross, so the weights add up to 3. The proof shows that no cut weighs more.

`faqe catalog` prints the schema and one request for each task. Save a request as `request.json`, change it and run `faqe solve < request.json`. The [reference](reference.md#request-fields) lists every field.

## What each task returns

| Tasks | Result |
| --- | --- |
| `maxcut` | A cut and its weight, with a proof that no cut weighs more when the graph is within reach |
| `independent_set`, `knapsack` | A heuristic solution and its score. It is not proved optimal |
| `spin` | Magnetization over time after an Ising quench |
| `nitrogen` | Selected configuration interaction energy of N₂ in hartree |
| `rcs` | Counts from a clipped random-circuit distribution, with bit zero on the right |
| `backtracking` | A witness, or an unknown status |
| `polynomial_learning` | The terms of a Boolean polynomial |
| `simon` | An estimate of the period |
| `amplitude_estimation` | An estimate with its probability distribution |
| `group_testing` | The detected items and whether the search was complete |

MaxCut improves every sampled cut by flipping single vertices, then searches for the largest cut exactly. Set `"refine": false` in the request to get raw samples, which is what the hardware benchmark compares.

The [algorithm pages](algorithms/) state the guarantee of each solver and the evidence for it.

## Check a MaxCut proof

The proof is an order for removing the vertices one at a time. Repeating the removal in that order gives the exact weight of the largest cut, so nobody has to trust the search that found the answer. The [checker](../verification/proof.py) needs only Python and runs no FAQE code.

```sh
faqe solve < request.json > answer.json
python verification/proof.py request.json answer.json
```

It prints `Proven. No cut weighs more than 3.0.` for the path above. If anything is wrong, it says what and exits with an error.

`proof` is null when the exact search would take too much time or memory, and with `"refine": false`. A larger cut may then exist. In our tests every random graph with three edges per vertex got a proof up to 100 vertices, as did every one with about nine edges per vertex up to 40. Larger graphs get one if they are sparse enough, such as a path or a narrow grid.

## Read a benchmark

```sh
faqe benchmark maxcut
faqe benchmark discovery
faqe benchmark rcs --width 12
faqe benchmark all
```

Compare `local` with `hardware` using the reported `metric`. For MaxCut a higher score is better, and for energy error a lower one is. A null hardware value means that no matching observation exists. `discovery` runs `backtracking`, `polynomial_learning`, `simon`, `amplitude_estimation` and `group_testing`.

MaxCut, knapsack and discovery ship with the executable. Spin, nitrogen, random circuit sampling (RCS) and independent set download checksum-verified inputs on first use. The full KAIST download for independent set is about 704 MB.

RCS computes probabilities from the original H2 gate programs. Without `--width` it runs all 60 circuits across six archives, about 14 MB in total. A full run can take minutes on Apple silicon and considerably longer on CPU alone.

## Rust library

```rust
use serde_json::json;

fn main() -> anyhow::Result<()> {
    let result = faqe::solve(json!({"task":"maxcut","n":3,"edges":[[0,1,1],[1,2,2]]}))?;
    assert_eq!(result["best"], 3.0);
    Ok(())
}
```

The [library](../rust/lib.rs) also exposes `faqe::catalog()`, `faqe::example("spin")` and `faqe::benchmark("spin", None, "auto")`.

For an individual [H2 circuit](../rust/circuits/archive.rs), `score` returns the uncapped linear XEB weight. Divide by 2ⁿ to recover the probability.

```rust
let archive = faqe::rcs::Archive::load(12)?;
let mut circuit = archive.circuit(0)?;
let probability = circuit.score(42)? / 4096.0;
```

## MCP server

```sh
codex mcp add faqe -- faqe mcp
```

Any client that speaks the Model Context Protocol over standard input and output can run `faqe mcp` or `faqe-mcp`. The [tools](reference.md#mcp-tools) match the commands.

## Cite a result

Include the commit, the task, the input and the seed, so that someone else can repeat the run. When you report a hardware comparison, also cite the [original experiment](../src/faqe/data/NOTICE.md).
