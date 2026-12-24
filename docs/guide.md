# FAQE guide

Install a binary, solve your own input, check an answer, judge a claim, read a benchmark and use the library or the MCP server.

[README](../README.md) · [Documentation](README.md) · [Guide](guide.md) · [Reference](reference.md)

## Find a task

| To | See |
| --- | --- |
| Install without Rust | [Install a prebuilt binary](#install-a-prebuilt-binary) |
| Solve your own problem | [Solve your own input](#solve-your-own-input) |
| Know what an answer promises | [What each task returns](#what-each-task-returns) |
| Confirm an answer without FAQE | [Check an answer](#check-an-answer) |
| Rule on someone else's answer | [Judge a claim](#judge-a-claim) |
| Compare with quantum hardware | [Read a benchmark](#read-a-benchmark) |
| Call FAQE from Rust | [Rust library](#rust-library) |
| Give FAQE to an agent | [MCP server](#mcp-server) |

## Install a prebuilt binary

Every [release](https://github.com/Porismo/Faqe/releases) has ready-made programs. Download and unpack the latest ones on a Mac with Apple silicon:

```sh
curl -fLO https://github.com/Porismo/Faqe/releases/latest/download/faqe-macos-arm64.tar.gz
tar -xzf faqe-macos-arm64.tar.gz
cd faqe-macos-arm64
```

Or on Linux on x86-64:

```sh
curl -fLO https://github.com/Porismo/Faqe/releases/latest/download/faqe-linux-x86_64.tar.gz
tar -xzf faqe-linux-x86_64.tar.gz
cd faqe-linux-x86_64
```

Then install them from that directory:

```sh
mkdir -p "$HOME/.local/bin"
install -m 755 faqe faqe-mcp "$HOME/.local/bin/"
export PATH="$HOME/.local/bin:$PATH"
```

Keep `$HOME/.local/bin` on your shell's path for later sessions. The programs run without Python, Rust or quantum credentials.

- **Mac.** The programs are tested on macOS 15. Apple has not notarized them, so macOS may block them if you download them in a web browser instead of with `curl`.
- **Linux.** The programs need glibc 2.38 or newer, which Ubuntu 24.04 and Debian 13 have. On older systems, [build from source](../README.md#install).
- **Checksums.** Each release lists them in `SHA256SUMS`. Download that file next to the archive and run `shasum -a 256 --ignore-missing -c SHA256SUMS`.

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
| `maxcut`, `independent_set`, `knapsack` | A solution and its score, with a proof that none is better when the problem is within reach |
| `spin` | Magnetization over time after an Ising quench, with an error bound |
| `nitrogen` | Selected configuration interaction energy of N₂ in hartree |
| `rcs` | Counts from a clipped random-circuit distribution, with bit zero on the right |
| `backtracking` | An assignment that satisfies every clause, or the status `none` |
| `polynomial_learning` | The terms of a Boolean polynomial |
| `simon` | An estimate of the period |
| `amplitude_estimation` | An estimate with its probability distribution and an error bound |
| `group_testing` | The detected items and whether the search was complete |

MaxCut improves every sampled cut by flipping single vertices, then searches for the largest cut exactly. If that is out of reach, it looks for a larger cut by simulated annealing, which takes up to half a second. Set `"refine": false` in the request to get raw samples, which is what the hardware benchmark compares.

The [algorithm pages](algorithms/) state the guarantee of each solver and the evidence for it.

## Check an answer

For nine of the eleven tasks nobody has to trust FAQE. The [checker](../verification/proof.py) confirms an answer from the request alone. It needs only Python and runs no FAQE code.

```sh
faqe solve < request.json > answer.json
python verification/proof.py request.json answer.json
```

It prints `Proven. No cut weighs more than 3.0.` for the path above. If anything is wrong, it says what and exits with an error.

| Task | What the checker confirms |
| --- | --- |
| `maxcut` | No cut weighs more |
| `independent_set` | No independent set is larger |
| `knapsack` | No packing is worth more |
| `backtracking` | The assignment satisfies every clause, or no assignment does |
| `polynomial_learning` | The polynomial gives the whole table |
| `simon` | The table has this period and no other |
| `group_testing` | These items are positive and no others |
| `spin` | No value is off by more than `error_bound` |
| `amplitude_estimation` | The estimate is within `error_bound` of the exact probability |

It cannot check `nitrogen`, which would take the whole wavefunction, or `rcs`, whose answer is a random sample.

The first three tasks return a `proof`: an order in which to remove or try the vertices, or a price for each resource. It lets the checker repeat the exact search quickly. A wrong proof cannot make a wrong answer pass.

`proof` is null when the exact search would take too much time or memory, and for MaxCut with `"refine": false`. A better answer may then exist. In our tests every random graph with three edges per vertex got a proof up to 100 vertices. With about nine edges per vertex, MaxCut got one up to 40 vertices and independent sets up to 120. Independent sets also got one on dense graphs, up to 150 vertices with a tenth of all possible edges and up to 440 with half of them. Larger graphs get one if they are sparse enough, such as a path or a narrow grid. Every random knapsack got one up to 150 items with one or two resources, and up to 40 items with five.

## Judge a claim

`faqe judge` rules on an answer from anywhere, such as a paper, a quantum computer or another solver. It takes one object with a `request` for `maxcut`, `independent_set` or `knapsack` and a `claim`. The claim is an `answer` in the form that `faqe solve` returns, its `value` or both.

```console
$ echo '{"request":{"task":"independent_set","n":5,"edges":[[0,1],[1,2],[2,3],[3,4]]},"claim":{"answer":[1,3]}}' | faqe judge
{"answer":[0,2,4],"best":3,"claimed":2,"mode":"judge","proof":{"elimination_order":[0,1,2,3,4]},"reason":"an answer worth 3 exists","task":"independent_set","verdict":"beaten"}
```

Vertices 1 and 3 of this path are independent, but 0, 2 and 4 are a larger set.

| Verdict | Meaning |
| --- | --- |
| `best_possible` | No answer is worth more, and FAQE's `answer` is worth the same |
| `beaten` | FAQE's `answer` is worth more |
| `impossible` | The claim has only a value, and no answer reaches it |
| `invalid` | The claimed answer breaks a rule or is not worth the claimed value |
| `open` | FAQE found nothing better but cannot rule it out, so `proof` is null |

FAQE solves the request before it looks at the claim, so the claim cannot change the answer it is compared with. For MaxCut, values that differ by less than a billionth of the total weight count as equal.

The checker confirms every verdict except `open`, again without FAQE.

```sh
faqe judge < claim.json > verdict.json
python verification/proof.py claim.json verdict.json
```

For the claim above it prints `Proven. The claim is beaten by FAQE's answer. No independent set has more than 3 vertices.` FAQE has judged [152 published hardware results](claims.md) this way.

## Read a benchmark

```sh
faqe benchmark maxcut
faqe benchmark discovery
faqe benchmark rcs --width 12
faqe benchmark all
```

Compare `local` with `hardware` using the reported `metric`. For MaxCut a higher score is better, and for energy error a lower one is. A null hardware value means that no matching observation exists. `discovery` runs `backtracking`, `polynomial_learning`, `simon`, `amplitude_estimation` and `group_testing`.

MaxCut, knapsack and discovery ship with the executable. Spin, nitrogen, random circuit sampling (RCS) and independent set download checksum-verified inputs on first use. If a server is too busy, FAQE tries again after 5, 20 and 60 seconds. The full KAIST download for independent set is about 704 MB.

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

The [library](../rust/lib.rs) also exposes `faqe::judge`, `faqe::catalog()`, `faqe::example("spin")` and `faqe::benchmark("spin", None, "auto")`.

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
