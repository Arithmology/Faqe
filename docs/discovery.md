# FAQE discovery

The five discovery tasks and what the evidence supports.

[README](../README.md) · [Documentation](README.md) · [Guide](guide.md) · [Reference](reference.md)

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

The local algorithms simulate ideal quantum operations using ordinary arrays. The hardware has noise. A complete truth table already costs 2ⁿ entries. The simulator can see every entry and the state preparation is explicit. Phase query counts describe the simulated circuit. They exclude preparing and validating those inputs, additional classical checks and the classical work to simulate each query. Direct classical methods were faster on the five primary comparisons in local checks. The nonlinear polynomial control compares two implementations of the same classical transform.

## Replay protocol

Use `faqe.catalog()["examples"]` for JSON inputs. `faqe.solve(request)`, the CLI and the local MCP server use the same schema. An integer mask has variable i in bit i, starting at zero. Tables have 2–4,096 entries and power-of-two length.

### Backtracking

Give `n` up to 12 and a list of clauses. Literals are signed, one-based variable numbers. A positive literal requires a set bit. An empty clause rejects every assignment. `bits` controls phase precision. If the walk finds no witness, `faqe solve` tries every assignment, so `status` is `found` or `none`. The benchmark scores the walk alone.

[Montanaro's walk](https://arxiv.org/abs/1509.02374) reflects about the even and odd stars of a pruned tree. The simulator merges equivalent subtrees, leaves marked nodes unchanged and weights the root's children by the square root of the remaining depth. The squared norm of the mean of the first 2^bits walk states gives the zero phase probability. Deterministic descent uses the larger child probability, preferring the zero branch for differences up to 10⁻¹². This uses full probabilities and can miss a solution at finite precision.

[Qrisp, Fig. 6 and §5](https://arxiv.org/pdf/2402.10060#page=14) supplied the nine 4×4 puzzles. Each instance hides the next letter in order a through i. We use three precision bits and derive binary domains from the revealed clues. A separate checker validates every row, column and box. Qrisp used a different tree and 10,000 shots on a simulator. We compare puzzle completion only. The 64 additional seven-variable 3-CNFs use seed 2407, 28 clauses and six precision bits. Exhaustive search found 58 satisfiable and six unsatisfiable. FAQE recovered 58 witnesses. The 3/8 detection threshold made zero errors on this batch. It cannot certify unsatisfiability.

### Polynomial learning

Give a binary `table` and an upper bound `degree` from 1 to 4. Each returned mask represents the product of its selected variables. Mask zero is the constant one. Combine terms by XOR. [Montanaro's finite differences](https://arxiv.org/abs/1105.3310) reduce the highest remaining degree to an affine function. A Bernstein–Vazirani measurement recovers its linear coefficients. The simulator fuses all layers into one packed Boolean Möbius transform. It returns the same ideal coefficients without running a separate transform per derivative.

[Wright et al., Fig. 3](https://arxiv.org/pdf/1903.08181#page=3) ran all 1,024 homogeneous ten-bit masks 500 times apiece. Their 78% aggregate is conditioned on the ancilla. We generate the matching truth tables and compare against singleton lookups. The 96 separate eight-bit controls use degree bounds 2–4, 32 per bound, with independent term inclusion probability 1/4 and seed 3742. The simulator and classical Möbius inversion both recovered all 96. There is no nonlinear hardware score.

### Simon

Supply a `table` of integer labels, `shots` and `seed`. The table must be injective or two-to-one with a common nonzero XOR period. The simulator validates the collisions and uses their XOR displacement to rank the uniform support of the input-register measurement. This preprocessing sees the period. Only the resulting samples go into binary elimination. The API checks a nonzero candidate against the table. Null means insufficient evidence. Zero denotes the injective case.

[Robertson et al.](https://github.com/reecejrobertson/simons-algorithm/tree/c3af1901916f8b29dfaa4605b34176ed7f7daabf/data/IonQAria) used all-ones periods. We regenerate their copy/XOR oracle for widths 2–12. For each of two runs per width, take the low n bits of the hardware results, reconstruct 8,200 measurements from frequencies and shuffle with seed 1200n + run. Generate the same number of local shots. The data lack original shot order. The recovery rates depend on the shuffle and decoder. They are our estimates from the archive.

We compare parity validity and total variation from the ideal law on all shots, including zero. Uniform random strings pass parity half the time. For recovery, use consecutive disjoint 4n blocks and drop the final incomplete block. The strict decoder requires exactly one free bit after elimination. A separate noise check chooses the unique nonzero mask satisfying the most equations. The same scoring applies to both sides, with equal weighting per run. A separate 128-case test varies labels and periods including zero. It checks against a classical first-collision scan on the same table.

### Amplitude estimation

Give real `amplitudes`, a list of distinct `good` indices and 1–12 phase `bits`. The solver normalizes the state. It sums the Fourier series of the two Grover eigenphases in closed form and folds symmetric phase bins. The result includes the modal estimate, all grid values and probabilities. A direct sum of squared amplitudes already provides an exact classical answer.

[IonQ Forte](https://github.com/ionq-publications/forte_aq29_data/tree/3713aaa8104c33f288096dc45f12371ee54ccfa5) supplies all nine AE input circuits and 22 runs on four through seven qubits. Read the initial RY/CNOT pair from each QASM, then compare the simulated folded bins with the archived ideal distribution to within 10⁻⁶. Weight measured variants by shots, with no plurality correction. The metric averages per-shot absolute error over the distribution, then over runs. It differs from error of the mode. These circuits sit near the phase grid. On 128 independent random 16-dimensional real states with five phase bits, seed 411, FAQE's expected error increased to 0.04415.

### Group testing

Give the complete binary `table` of pooled OR answers. Index x represents the pool selected by its bits. A phase query and Hadamards sample a subset of the positive items. The simulation derives the active mask while validating the OR promise. Only draws and ordinary pool checks drive recovery. Remove detected items and randomly restrict the pool after empty draws. The method is a Fourier sampling heuristic for [combinatorial group testing](https://arxiv.org/abs/1311.6777). It makes no optimal query claim. The output separates phase queries from ordinary pool checks. When `complete` is false the list is partial and the benchmark counts a miss.

With exactly one positive, OR equals parity. [Table 3](https://arxiv.org/pdf/1903.03276#page=15) gives IBM Rueschlikon rates of 42%, 70% and 54% for the three one-hot masks at 3, 5 and 7 input bits, 8,192 trials each. There are no multi-positive hardware results here. All 247 eight-item masks with two or more positives were tried with a 16-query cap. The initial check seeded each run with its mask and found 245/247. To make the random stream independent of the answer, a second check uses the same 16 seeds, 0–15, for every mask. It found 3,951/3,952. Classical singleton checks solved every case.

## Checks and timings

`python verification/discovery.py` runs the installed CLI and checks the archive coverage and regression values. CI keeps the full JSON. The independent [tests](../tests/test_discovery.py) compare small walks with dense reflections, amplitude estimation with the full inverse Fourier circuit, Simon with both registers, and polynomial recovery with all 256 three-input Boolean functions.

`elapsed_seconds` includes the whole benchmark including any downloads. Paired solver timings exclude input generation, scoring and transport. They cover the nine Sudoku cases, the polynomial and group batches, Simon's randomized control and the nine distinct amplitude circuits. They are single-run diagnostics. They do not measure quantum processor runtime or establish a cost advantage.

## Optimization audit

The 0.2.0 profile showed 1,053 subtree probability requests, 5,472 polynomial Walsh transforms, 21,280 pooled OR transforms and 17,228 transforms in the Simon agreement scorer. The amplitude solver stored a sequence of two-component rotations. The following reductions preserve the target observable within the tested tolerances.

- **Backtracking.** Track unsatisfied clauses as a bit mask. Equal masks at the same depth have the same continuation. Keep branch order for witnesses, but identify reflected subtrees by their unordered child shapes. For each shape define the return series G(z) = 1 + 2 Σₖ₌₁…ᴹ⁻¹ ⟨root|Wᵏ|root⟩ zᵏ, with M = 2ᵇ. A marked leaf has coefficients 1, 2, 2, … and a rejected leaf has 1, −2, 2, …. Eliminating the returning waves of the two child reflections gives the equation below. S is the sum of the child series. The weight w is one internally and the remaining depth at a subtree root.

      G = ((1 − z) + (1 + z) w S) / ((1 + z) + (1 − z) w S)   mod zᴹ

  Multiply coefficient k by (M − k)/M² and sum to get the zero-bin probability. Each unweighted series is built once. Weighted roots are evaluated only for requested branch decisions. At one precision bit only the root reflection matters. For 12 unconstrained variables the 8,191 logical nodes use 12 internal shapes. In general there can still be exponentially many states. The API limits the tree to 12 variables and M to 512. The 2,097,664 coefficient bound covers retained unweighted series, excluding state keys, scratch and output.
- **Polynomial learning.** Byte S after all XOR butterflies equals the mixed Boolean derivative on S at zero. For the highest residual degree this is the measured affine slope. Computing all derivatives at once also detects any term above the promised degree. Work scales with n passes over 2ⁿ input bytes. There is no separate coefficient vector per derivative.
- **Simon.** For period s, valid words satisfy x·s = 0 over GF(2). Insert the parity bit at the lowest set position of s so higher bits determine it and ranks stay sorted. Process at most 512 draws per block. Once the equations leave one free direction, each remaining sample requires only one parity check. Validation still needs a set of distinct labels. The separate agreement scorer batches complete groups into at most 65,536 signed 16-bit cells per vote array.
- **Amplitude estimation.** Let t = M atan2(‖good‖, ‖bad‖)/π. The geometric series gives mass [sin(πt)/(M sin(π(t−k)/M))]² at k. Add the reflected partner once for interior bins. At a grid point use the limiting unit mass. The solver produces M/2 + 1 bins without storing the rotation history.
- **Group testing.** With k active positives, each nonempty subset has mass 4/4ᵏ. The zero bin gets the remainder. Decode one uniform variate into a subset ordinal and scatter it into the available bit positions. The next query depends on that draw. The full input is still validated once per solve.

The archive reader parses numeric Aria frequencies directly. It verifies the Forte checksum, locates all amplitude-estimation rows from the type column and decodes only their required fields. The byte limits and row order depend on the pinned revision. Review both when changing that source.

### Reproducing the paired run

On 18 December 2026 we compared 0.2.0 (commit `4de23e3`) with 0.2.1 on an Apple M1 Max using CPython 3.13.18 and NumPy 2.5.5. [Raw measurements](../verification/discovery-performance.json) include all seven randomized pairs. Each time is the median for the entire indicated batch of prepared solver calls, including preprocessing and output. Short batches were repeated within each timing. The last row is a separate, complete Python replay including cached archive reads, case generation, controls and scoring. It excludes interpreter startup, downloads and CLI serialization.

| Workload | Calls | 0.2.0 ms | 0.2.1 ms | Speedup | Peak traced bytes before → after |
|---|---:|---:|---:|---:|---:|
| Backtracking | 73 | 380.83 | 53.10 | 7.17× | 184,278 → 30,768 |
| Polynomial learning | 1,120 | 184.39 | 19.76 | 9.33× | 52,080 → 4,605 |
| Simon | 150 | 82.90 | 20.89 | 3.97× | 411,907 → 330,532 |
| Amplitude estimation | 137 | 7.99 | 1.21 | 6.57× | 6,368 → 2,049 |
| Group testing | 4,202 | 855.15 | 58.73 | 14.56× | 17,727 → 1,712 |
| Cached discovery suite | 1 | 2,603.72 | 543.05 | 4.79× | 69,890,823 → 1,867,015 |

Peak figures come from separate `tracemalloc` replays. They exclude the prepared solver inputs, mapped file pages and any untracked native memory. They cannot establish a process memory ceiling. The ratios compare FAQE versions on one machine.

Every benchmark score held. The largest amplitude output difference was 3.34 × 10⁻¹⁵ or less. One tied backtracking decision changed the valid witness. In a separate 250-case stress test varying precision, 15 witness results changed at ties. Eleven returned a different valid assignment, three went from found to unknown and one from unknown to found. Root probability differences stayed below 1.87 × 10⁻¹⁴. Finite precision can change search outcomes even with close probability agreement.

Run from the checkout with the candidate wheel installed. The paired runner loads code from a trusted copy of the baseline. It reads the same verified data cache for both versions.

```sh
baseline=$(mktemp -d)
git archive 4de23e3 src/faqe | tar -xf - -C "$baseline"
python verification/discovery.py > discovery.json
python verification/performance.py "$baseline/src" > paired.json
milfoil verification/bounds.json
```
