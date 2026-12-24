# FAQE reference

Commands, tasks, request fields and settings.

[README](../README.md) · [Documentation](README.md) · [Guide](guide.md) · [Reference](reference.md)

## Commands

| Command | What it does |
| --- | --- |
| `faqe catalog` | Print the request schema and one example of each task |
| `faqe solve < request.json` | Solve the request on standard input |
| `faqe judge < claim.json` | Rule on the claim on standard input |
| `faqe example [TASK]` | Run the built-in example of one task, or of all eleven |
| `faqe benchmark TASK` | Compare a task with its archive. `TASK` is a task name, `discovery` or `all` |
| `faqe mcp` | Serve the Model Context Protocol over standard input and output |
| `faqe --version` | Print the version |

| Option of `benchmark` | Meaning |
| --- | --- |
| `--width N` | For `rcs`, run only the circuits on `N` qubits |
| `--backend auto` or `--backend fresh` | For `rcs`, both compute probabilities from the original gate programs |

Results and errors are JSON. An error is an object with an `error` field.

## Request fields

Every request has a `task`. The table follows [catalog.json](../rust/catalog.json), which `faqe catalog` prints in full.

| Task | Field | Accepts | |
| --- | --- | --- | --- |
| `maxcut` | `n` | integer from `1` to `4096` | required |
| | `edges` | list of up to `100000` triples `[u, v, weight]` | required |
| | `shots` | integer from `1` to `4096` | default `4096` |
| | `seed` | integer from `0` to 2⁶⁴ − 1 | default `0` |
| | `refine` | boolean | default `true` |
| `independent_set` | `n` | integer from `1` to `4096` | required |
| | `edges` | list of up to `100000` pairs | required |
| | `seed` | integer from `0` to 2⁶⁴ − 1 | default `0` |
| `knapsack` | `values` | list of `1` to `512` integers | required |
| | `weights` | list of `1` to `512` lists | required |
| | `capacity` | list integers | required |
| | `shots` | integer from `1` to `4096` | default `1000` |
| | `seed` | integer from `0` to 2⁶⁴ − 1 | default `0` |
| `spin` | `n` | integer from `2` to `256` | default `32` |
| | `times` | list of `1` to `4096` numbers | required |
| `nitrogen` | `bond_angstrom` | number from `0.7` to `3` | default `1.1` |
| `rcs` | `n` | integer from `1` to `512` | required |
| | `family` | one of `cycle`, `pairs`, `clique`, `custom` | default `custom` |
| | `gates` | list of up to `5000` gates | optional |
| | `shots` | integer from `1` to `4096` | default `100` |
| | `seed` | integer from `0` to 2⁶⁴ − 1 | default `0` |
| | `cells` | integer from `0` to `65536` | default `65536` |
| `backtracking` | `n` | integer from `1` to `12` | required |
| | `clauses` | list of up to `1024` lists | required |
| | `bits` | integer from `1` to `9` | default `6` |
| `polynomial_learning` | `table` | list of `2` to `4096` integers | required |
| | `degree` | integer from `1` to `4` | default `2` |
| `simon` | `table` | list of `2` to `4096` integers | required |
| | `shots` | integer from `1` to `4096` | default `32` |
| | `seed` | integer from `0` to 2⁶⁴ − 1 | default `0` |
| `amplitude_estimation` | `amplitudes` | list of `2` to `4096` numbers | required |
| | `good` | list of up to `4096` integers | required |
| | `bits` | integer from `1` to `12` | default `5` |
| `group_testing` | `table` | list of `2` to `4096` integers | required |
| | `shots` | integer from `1` to `128` | default `16` |
| | `seed` | integer from `0` to 2⁶⁴ − 1 | default `0` |

Edges join vertices numbered from zero. In `backtracking`, a clause lists literals numbered from one, and a negative number negates the variable. A `table` has one entry per input, so its length is a power of two.

## Claim fields

`faqe judge` takes a `request` for `maxcut`, `independent_set` or `knapsack` and a `claim` with at least one of these fields.

| Field | Accepts |
| --- | --- |
| `answer` | list of integers, in the form that `faqe solve` returns for the task |
| `value` | number, what `faqe solve` calls `best` |

The result holds FAQE's own `best`, `answer` and `proof` and adds three fields.

| Field | Meaning |
| --- | --- |
| `verdict` | `best_possible`, `beaten`, `impossible`, `invalid` or `open`, as the [guide](guide.md#judge-a-claim) explains |
| `reason` | Why, in words |
| `claimed` | The claimed value, or what the claimed answer is worth. Null if the answer is invalid and no value was claimed |

## Settings

| Variable | Meaning |
| --- | --- |
| `FAQE_CACHE` | Where downloaded archives are kept. The default is `~/.cache/faqe` |

## MCP tools

| Tool | Matches |
| --- | --- |
| `catalog()` | `faqe catalog` |
| `solve(request)` | `faqe solve` |
| `judge(request, claim)` | `faqe judge` |
| `example(task)` | `faqe example` |
| `benchmark(task, width=None, backend="auto")` | `faqe benchmark` |

## Data

Each archived file has a pinned revision, a size limit and a SHA-256 in [sources.json](../src/faqe/data/sources.json). The [notices](../src/faqe/data/NOTICE.md) give the source and terms of every dataset, including the noncommercial restriction on the IonQ Forte data.
