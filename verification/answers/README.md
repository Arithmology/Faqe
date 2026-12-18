# Exact answer experiment

Compare a computation of the application answer with the strongest direct method measured here. Keep the original distribution tests separate. A win here says nothing about sampling speed or quantum advantage.

## Rules fixed before timing

- Capture the unmodified discovery inputs, including the 64 Boolean formulas, 96 nonlinear functions, 128 relabeled Simon tables, 128 off-grid states and all 247 multi-positive masks. Seed repeats of identical deterministic questions count once. Preserve all original draws in the separate simulation replay.
- Each method receives the same promised input in the same layout. Charge all solver preprocessing and output in the timed call. Exclude the common capture, input conversion, promise checking, transport and independent grading. No known answers, case indexes, persistent caches or hardware observations enter a kernel. Use one CPU thread and the same optimization flags.
- Require a verified witness or correct empty result, exact coefficient bits, exact period, normalized probability within 2 × 10⁻¹⁵ of a high-precision reference, or exact positive mask. The simulation still has to meet its existing, separate score checks.
- Use seven pairs for the pilot, then 21 randomized rounds with the same case order per method in each round. Report medians and ranges. A win requires a median improvement of at least 5% against every comparator and faster times in at least 18 of 21 rounds against each. Require primary and control wins to count a task. On the tiny one-positive group test also require all item positions, since the archive uses only the first.
- Bound workspace by the stated problem size. Use only requested cases. Do not retain earlier input answers. Benchmarks intentionally repeat entire runs for timing. Report the limits of these measurements and keep negative results.

## Result on Apple M1 Max

Two of five application tasks cleared the rule on this machine. Each of the 1,726 timed inputs across the eleven cohorts passed the answer check. A further 1,251 cases checked correctness outside timing. The [raw 21 rounds](m1-max.json) include every control, the compiler, iteration counts and per-round times.

| Application | Input cohort | Cases | Candidate ns | Fastest tested control ns | Ratio | Pass |
|---|---|---:|---:|---:|---:|---|
| Backtracking | Sudoku | 9 | 10.72 | 11.10 | 1.03× | No |
| | Random CNF | 64 | 23.36 | 32.96 | 1.41× | Yes |
| Polynomial | Linear masks | 1,024 | 2.95 | 3.61 | 1.22× | Yes |
| | Degrees 2–4 | 96 | 11.38 | 13.44 | 1.18× | Yes |
| Simon | Aria oracle inputs | 11 | 23.49 | 32.23 | 1.37× | Yes |
| | Relabeled tables | 122 | 8.07 | 9.03 | 1.12× | Yes |
| Amplitude | Forte states | 7 | 0.58 | 0.58 | Same arithmetic | No |
| | Off-grid states | 128 | 1.41 | 1.54 | 1.09× | Yes |
| Group testing | Published cases | 3 | 0.76 | 1.00 | Same first probe as early exit | No |
| | All one-positive positions | 15 | 1.31 | 1.19 | 0.91× | No |
| | Two or more positives | 247 | 1.09 | 1.84 | 1.69× | Yes |

Numbers are median throughput per prepared input in a hot batch. Ratios divide control time by candidate time. They exclude Python validation, constructing and deduplicating the batch, generating reference answers, compiling and starting the process. These are small, cache-sensitive kernels. The pilots informed the implementations on the same cohorts. The 21 timing rounds test repeatability, not generalization. A check can pass on one CPU and fail on another.

## What was computed

These are classical experiments on a restricted set of promised inputs. A candidate computes only the requested answer. It does not reproduce the intermediate quantum state, query complexity, noise or distribution. FAQE's [full discovery replay](../../docs/DISCOVERY.md) remains the independent check of simulation quality. The experiment is outside the installed package.

- **Backtracking** intersects literal support in one 64- or 128-bit set. For larger formulas it factors out clauses shared across all 128-assignment blocks and applies the remaining constraints only as each block is needed. Controls are scalar search and independent 64- and 128-bit evaluation. Up to nine variables and 32 clauses of at most three literals are allowed. The candidate retains at most 32 residual masks and 32 tile selectors. Each returned witness is checked against the original clauses and, for Sudoku, the actual grid. The empty result requires an exhaustive independent check.
- **Polynomial learning** shifts six basis probes into the same neighborhood as a seventh, then removes the shared phase. A multiply extracts four bits in one load. For degree d the coefficient at S only depends on input values at subsets of S. Rows whose five upper bits have weight above d cannot contribute. Omit these rows, run the packed transform and clear coefficients outside the degree promise. Controls use direct and packed coordinate reads or full byte and [bitwise Boolean transforms](https://arxiv.org/abs/1905.08649). The nonlinear result occupies four 64-bit words.
- **Simon** uses the [complementary subspaces method](https://arxiv.org/abs/2104.14436) on small explicit educational tables with n-bit labels. A one-byte tag encodes which half supplied a label and its index within that half. This halves the inverse-map workspace compared with 16-bit indices. Only the first collision is needed. The controls scan for the label at zero, use a hash table, or use a direct 16-bit map. Both direct maps get the same fixed-size initialization optimizations. Widths run from 2 through 12, with up to 127 probes and 4,096 candidate tag bytes.
- **Amplitude estimation** on the two nonzero Forte coordinates reduces to the direct ratio of squared amplitudes. Both the candidate and a control use the same fused multiply-add, so no win is possible on that row under the rule. For random states, four independent pairs of reductions sum the even and odd weights. Controls use ordinary and fused accumulation. The target is the normalized probability, graded with decimal arithmetic.
- **Group testing** checks the first item under a one-positive promise and uses binary pools on the unresolved items. Multiple positives use the packed coordinate projection. Controls query individual items, use early termination when justified, or code the index directly in pooled answers. The three published one-positive masks all select the first item. The candidate and early termination perform the same first probe, so the timing difference cannot establish an improvement on that cohort.

## Reproduction and limits

Use the installed FAQE wheel and a little-endian host with a C++17 compiler supporting 128-bit integers. Run from the repository root.

```sh
python verification/discovery.py > discovery.json
python verification/answers/run.py > answers.json
```

The first command grades the original simulations on every published run. The second captures the same solver inputs through the existing generators. It folds repeated seeds and equivalent deterministic questions before timing both sides. The 22 Aria runs give 11 tables, 128 randomized cases give 122 distinct tables and nine Forte circuits give seven distinct input states. Phase precision matters to the simulation but leaves the direct probability unchanged. Repeated disjunctions differing only in literal order are also folded. No result or grade enters the native input. The first 21-round trial had retained six repeated Simon inputs and two repeated amplitude states. Removing them and the duplicate clauses left the same two task wins.

Each kernel handles the requested batch in order. There is no queue of future requests, retained history between invocations, heap allocation in the candidate kernels or randomized retry. Operations on a packed word can include unused lanes. These properties concern logical work, without claims about processor speculation or every elementary operation. The largest candidate stack frame reported by Apple Clang with `-fstack-usage` was 4,224 bytes. That excludes the shared input, output, test harness, compiler constants and any library callees. The native harness caps a timed batch at 1,024 rows. Dense truth tables still grow exponentially with input width.

Use `--rounds 1` for correctness only. CI archives a full comparison per operating system. Incorrect answers fail CI. Performance is reported separately from correctness.
