# Discovery benchmarks

Run `faqe benchmark discovery` with the installed wheel. The first run downloads about 13 MB from the linked archives. Each file has a pinned revision, byte limit and SHA-256 in [sources.json](../src/faqe/data/sources.json). Subsequent runs reuse verified files from `FAQE_CACHE` or `~/.cache/faqe`. See [data terms](../src/faqe/data/NOTICE.md), including the noncommercial restriction for the IonQ Forte data. No library sends a hardware job.

## What the evidence supports

| Question and metric | Direct classical | FAQE simulation | Hardware | Scope |
|---|---:|---:|---:|---|
| Backtracking, verified Sudoku witness | 9/9 | 9/9 | — | Same puzzles as a published simulation |
| Polynomial learning, exact linear mask | 100% | 100% | 78% | Published linear case only |
| Simon, valid measurement | — | 100% | 83.87% | 22 measured Aria distributions |
| Simon, recovered period, strict rank | 100% | 99.97% | 13.74% | Reconstructed batches of 4n shots |
| Simon, recovered period, most agreements | 100% | 99.97% | 73.96% | Same batches, nonzero candidates, ties fail |
| Amplitude estimation, expected absolute error ↓ | 0 | 0.000467 | 0.272560 | 22 measured Forte runs |
| Group testing, exact set | 100% | 100% | 55.33% | Three published one-positive cases only |

The hardware columns have different meanings. `measured` uses published distributions and our own scoring. `special_case` uses a rate reported in a paper for a narrower task. `no_matching_hardware` leaves hardware null. These rows do not establish a general speedup or hardware equivalence. There is no suite average. The two special cases both use Bernstein–Vazirani.

The local algorithms simulate ideal quantum operations using ordinary arrays. The hardware has noise. A complete truth table already costs 2ⁿ entries. The simulator can see every entry and the state preparation is explicit. Phase query counts describe the simulated circuit. They exclude preparing and validating those inputs, additional classical checks and the classical work to simulate each query. Direct classical methods were faster in local checks.

## Replay protocol

Use `faqe.catalog()["examples"]` for JSON inputs. `faqe.solve(request)`, the CLI and the local MCP server use the same schema. An integer mask has variable i in bit i, starting at zero. Tables have 2–4,096 entries and power-of-two length.

### Backtracking

Give `n` up to 12 and a list of clauses. Literals are signed, one-based variable numbers. A positive literal requires a set bit. An empty clause rejects every assignment. `bits` controls phase precision. A missing witness means unknown.

[Montanaro's walk](https://arxiv.org/abs/1509.02374) reflects about the even and odd stars of a pruned tree. The simulator materializes the tree, leaves marked nodes unchanged and weights the root's children by the square root of the remaining depth. The squared norm of the mean of the first 2^bits walk states gives the zero phase probability. Deterministic descent uses the larger child probability. This uses full probabilities and can return unknown at finite precision.

[Qrisp, Fig. 6 and §5](https://arxiv.org/pdf/2402.10060#page=14) supplied the nine 4×4 puzzles. Each instance hides the next letter in order a through i. We use three precision bits and derive binary domains from the revealed clues. A separate checker validates every row, column and box. Qrisp used a different tree and 10,000 shots on a simulator. We compare puzzle completion only. The 64 additional seven-variable 3-CNFs use seed 2407, 28 clauses and six precision bits. Exhaustive search found 58 satisfiable and six unsatisfiable. FAQE recovered 58 witnesses. The 3/8 detection threshold made zero errors on this batch. It cannot certify unsatisfiability.

### Polynomial learning

Give a binary `table` and an upper bound `degree` from 1 to 4. Each returned mask represents the product of its selected variables. Mask zero is the constant one. Combine terms by XOR. [Montanaro's finite differences](https://arxiv.org/abs/1105.3310) reduce the highest remaining degree to an affine function. A Walsh transform recovers its linear coefficients. Remove the recovered layer and repeat.

[Wright et al., Fig. 3](https://arxiv.org/pdf/1903.08181#page=3) ran all 1,024 homogeneous ten-bit masks 500 times apiece. Their 78% aggregate is conditioned on the ancilla. We generate the matching truth tables and compare against singleton lookups. The 96 separate eight-bit controls use degree bounds 2–4, 32 per bound, with independent term inclusion probability 1/4 and seed 3742. The simulator and classical Möbius inversion both recovered all 96. There is no nonlinear hardware score.

### Simon

Supply a `table` of integer labels, `shots` and `seed`. The table must be injective or two-to-one with a common nonzero XOR period. The simulator groups equal outputs, sums the XOR autocorrelation, and transforms it into the exact input-register probability law. This step sees the collisions. Only the resulting samples go into binary elimination. The API checks a nonzero candidate against the table. Null means insufficient evidence. Zero denotes the injective case.

[Robertson et al.](https://github.com/reecejrobertson/simons-algorithm/tree/c3af1901916f8b29dfaa4605b34176ed7f7daabf/data/IonQAria) used all-ones periods. We regenerate their copy/XOR oracle for widths 2–12. For each of two runs per width, take the low n bits of the hardware results, reconstruct 8,200 measurements from frequencies and shuffle with seed 1200n + run. Generate the same number of local shots. The data lack original shot order. The recovery rates depend on the shuffle and decoder. They are our estimates from the archive.

We compare parity validity and total variation from the ideal law on all shots, including zero. Uniform random strings pass parity half the time. For recovery, use consecutive disjoint 4n blocks and drop the final incomplete block. The strict decoder requires exactly one free bit after elimination. A separate noise check chooses the unique nonzero mask satisfying the most equations. The same scoring applies to both sides, with equal weighting per run. A separate 128-case test varies labels and periods including zero. It checks against a classical first-collision scan on the same table.

### Amplitude estimation

Give real `amplitudes`, a list of distinct `good` indices and 1–12 phase `bits`. The solver normalizes the state. It simulates the Grover rotation in the two-dimensional good/bad plane, Fourier transforms the sequence of powers and folds symmetric phase bins. The result includes the modal estimate, all grid values and probabilities. A direct sum of squared amplitudes already provides an exact classical answer.

[IonQ Forte](https://github.com/ionq-publications/forte_aq29_data/tree/3713aaa8104c33f288096dc45f12371ee54ccfa5) supplies all nine AE input circuits and 22 runs on four through seven qubits. Read the initial RY/CNOT pair from each QASM, then compare the simulated folded bins with the archived ideal distribution to within 10⁻⁶. Weight measured variants by shots, with no plurality correction. The metric averages per-shot absolute error over the distribution, then over runs. It differs from error of the mode. These circuits sit near the phase grid. On 128 independent random 16-dimensional real states with five phase bits, seed 411, FAQE's expected error increased to 0.04415.

### Group testing

Give the complete binary `table` of pooled OR answers. Index x represents the pool selected by its bits. A phase query and Hadamards sample a subset of the positive items. Remove detected items and randomly restrict the pool after empty draws. The method is a Fourier sampling heuristic for [combinatorial group testing](https://arxiv.org/abs/1311.6777). It makes no optimal query claim. The output separates phase queries from ordinary pool checks. When `complete` is false the list is partial and the benchmark counts a miss.

With exactly one positive, OR equals parity. [Table 3](https://arxiv.org/pdf/1903.03276#page=15) gives IBM Rueschlikon rates of 42%, 70% and 54% for the three one-hot masks at 3, 5 and 7 input bits, 8,192 trials each. There are no multi-positive hardware results here. All 247 eight-item masks with two or more positives were tried with a 16-query cap. The initial check seeded each run with its mask and found 245/247. To make the random stream independent of the answer, a second check uses the same 16 seeds, 0–15, for every mask. It found 3,951/3,952. Classical singleton checks solved every case.

## Checks and timings

`python verification/discovery.py` runs the installed CLI and checks the archive coverage and regression values. CI keeps the full JSON. The independent [tests](../tests/test_discovery.py) compare small walks with dense reflections, amplitude estimation with the full inverse Fourier circuit, Simon with both registers, and polynomial recovery with all 256 three-input Boolean functions.

`elapsed_seconds` includes the whole benchmark including any downloads. Paired solver timings exclude input generation, scoring and transport. They cover the nine Sudoku cases, the polynomial and group batches, Simon's randomized control and the nine distinct amplitude circuits. They are single-run diagnostics. They do not measure quantum processor runtime or establish a cost advantage.
