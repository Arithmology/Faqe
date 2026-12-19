# Exact answer experiment

Compare a computation of the application answer with the strongest direct method measured here. Keep the original distribution tests separate. A win here says nothing about sampling speed or quantum advantage.

## Rules fixed before timing

- Capture the unmodified discovery inputs, including the 64 Boolean formulas, 96 nonlinear functions, 128 relabeled Simon tables, 128 off-grid states and all 247 multi-positive masks. Seed repeats of identical deterministic questions count once. Preserve all original draws in the separate simulation replay.
- Each method receives the same promised input in the same layout. Charge all solver preprocessing and output in the timed call. Exclude the common capture, input conversion, promise checking, transport and independent grading. No known answers, case indexes, persistent caches or hardware observations enter a kernel. Use one CPU thread and the same optimization flags.
- Require a verified witness or correct empty result, exact coefficient bits, exact period, normalized probability within 2 × 10⁻¹⁵ of a high-precision reference, or exact positive mask. The simulation still has to meet its existing, separate score checks.
- Use seven pairs for the pilot, then 21 randomized rounds with the same case order per method in each round. Report medians and ranges. A win requires a median improvement of at least 5% against every comparator and faster times in at least 18 of 21 rounds against each. Require primary and control wins to count a task. On the tiny one-positive group test also require all item positions, since the archive uses only the first.
- Bound workspace by the stated problem size. Use only requested cases. Do not retain earlier input answers. Benchmarks intentionally repeat entire runs for timing. Report the limits of these measurements and keep negative results.

## Division-free Apple experiment

On Apple Silicon, use the same wheel, cases and win criteria with the alternative enabled.

```sh
python verification/answers/run.py --division-free > apple.json
python verification/answers/profiling.py --division-free dist/apple-profile
```

Only the candidate probability kernel changes. The default retains direct division because it was faster. The alternative must also match the default bit for bit on both state shapes. These extra comparisons run outside timing. The profile includes assembly for the alternative, its helper and the unchanged division controls.

- **Forte** has at most two nonzero coordinates. Compute the numerator and fused norm once. A fused multiply-add computes (1 − norm) × (1 + 2⁻⁵²) in a single rounding. The guard accepts only one and its predecessor. The rounding argument below applies to both. Neighboring states share NEON instructions in separate lanes.
- **Off-grid** states keep the original reduction order. Two reciprocal refinements give enough precision for a quotient correction. The final residual chooses the nearest representable result by comparison with half a spacing times the norm. Negative residuals use the spacing below the estimate, including at a power of two. See the [exact residual theorem and rounding algorithms](https://perso.ens-lyon.fr/jean-michel.muller/ASAP2010-a.pdf).
- **Extreme scales and tails** use a scalar calculation when needed. It separates the exponents and scales the significands into units of the final result before rounding. A residual comparison handles halfway cases with ties to even. This avoids double rounding of subnormals. The method assumes round-to-nearest and gradual underflow. As in the original comparison, input squaring and accumulation must yield a finite, positive norm.

In the [five-CPU comparison](https://github.com/Arithmology/Faqe/actions/runs/50353784306), the M2 Pro VM passed four tasks in each of three processes. Median candidate and fastest-control times were 0.74 and 0.55 ns per Forte input, and 2.58 and 1.44 ns off grid. The M1 Max also lost both comparisons. The Apple builds contained no divide instruction in the alternative or its scalar helper. The probability frame used 208 bytes. No result history, retry or second solver is used in the candidate.

The same revision tested wider Simon comparison masks and advanced input and output pointers once per group of three queries on AVX-512. With GCC 15, Xeon 8573C passed all five in 3/3 processes and EPYC 9V45 and 9V74 each passed in 6/6. With GCC 13, 9V45 failed linear learning in 6/6. These are counts from the linked sample. Timing depends on compiler, exposed features and host load.

## Earlier CPU profiles

Revision [87bdfd0](https://github.com/Arithmology/Faqe/actions/runs/50345572559) changes three operations identified by the samples and disassembly. On x86 the support test stays in vector registers until a clause leaves no possible witness. Most x86 builds with fast bit extraction move a load by one byte to include the next power of two. The Zen 4 AVX-512 build retains the translated basis. The one-positive decoder tests the raw word before computing the projection. A nonzero byte at index three implies a positive at index one or two under the pool contract.

The decoder processes two supplied rows at a time, as does linear learning on AVX2 builds without AVX-512BW. An odd last row runs alone. After timing, the runner checks output and bounds for zero through three rows. The report lists compiler features under `native_features`. Hosted machines with the same model name can expose different vector instructions.

The table counts successful processes in the follow-up sample on 18 December 2026. A process must pass all five tasks together for the last column. This includes nine local M1 Max processes and six hosted workflows ([1](https://github.com/Arithmology/Faqe/actions/runs/50345572559), [2](https://github.com/Arithmology/Faqe/actions/runs/50345912036), [3](https://github.com/Arithmology/Faqe/actions/runs/50346270642), [4](https://github.com/Arithmology/Faqe/actions/runs/50346831974), [5](https://github.com/Arithmology/Faqe/actions/runs/50347115395), [6](https://github.com/Arithmology/Faqe/actions/runs/50347330750)). The last two processors were additional hosts. The workflows ran the same kernel source with the eleven original input fingerprints. Hosted CPU selection is uncontrolled.

| Processor | Runs | Backtracking | Polynomial | Simon | Amplitude | Group | All five |
|---|---:|---:|---:|---:|---:|---:|---:|
| Apple M1 Max | 9 | 8 | 8 | 8 | 0 | 6 | 0 |
| Apple M2 Pro (Virtual) | 18 | 18 | 18 | 18 | 0 | 18 | 0 |
| AMD EPYC 9V74 80-Core Processor | 15 | 15 | 15 | 15 | 15 | 15 | 15 |
| AMD EPYC 9V45 96-Core Processor | 15 | 15 | 15 | 15 | 15 | 12 | 12 |
| INTEL(R) XEON(R) PLATINUM 8573C | 6 | 6 | 6 | 6 | 6 | 6 | 6 |
| AMD EPYC 7763 64-Core Processor | 18 | 7 | 18 | 18 | 17 | 15 | 6 |
| Intel(R) Xeon(R) 6975P-C | 6 | 0 | 6 | 6 | 6 | 6 | 0 |

The Xeon 8573C ran with GCC 13 and 15. The EPYC 9V45 misses were confined to the three published single-positive requests. On Apple, the Forte calculation ties its fused control by construction. Checking for a unit norm, correcting the significand and pairing divisions cost more than direct division in M1 Max pilots. Several other M1 Max comparisons missed the 18-round threshold despite faster medians. Maximum observed absolute probability error was below 1.12 × 10⁻¹⁶. These measurements do not establish consistent five-task wins across processors.

## Previous cross-platform results

On 18 December 2026, [revision 9b43f88](https://github.com/Arithmology/Faqe/actions/runs/50292874253) cleared all five tasks in three independent processes on Linux x86-64 (AMD EPYC 9V74, GCC 15.2). The virtual M2 Pro cleared three in each process. The M1 Max cleared three, two and four. Both Apple systems used Apple Clang 17. These runs shared all eleven input fingerprints.

Each entry gives the median of three control-to-candidate ratios, then the number of 21-round comparisons that passed. Higher ratios favor the candidate. A task passes only when every required cohort passes in the same process.

| Cohort | M1 Max | M2 Pro | Linux EPYC |
|---|---:|---:|---:|
| Sudoku | 1.15× · 3/3 | 1.14× · 3/3 | 1.16× · 3/3 |
| Random CNF | 1.18× · 3/3 | 1.19× · 3/3 | 1.48× · 3/3 |
| Linear masks | 1.23× · 3/3 | 1.20× · 3/3 | 1.10× · 3/3 |
| Degrees 2–4 | 1.18× · 3/3 | 1.14× · 3/3 | 3.80× · 3/3 |
| Aria tables | 1.37× · 2/3 | 1.27× · 3/3 | 1.52× · 3/3 |
| Relabeled tables | 1.27× · 3/3 | 1.35× · 3/3 | 1.41× · 3/3 |
| Forte states | 1.00× · 0/3 | 1.00× · 0/3 | 1.30× · 3/3 |
| Off-grid states | 1.09× · 3/3 | 1.10× · 3/3 | 1.97× · 3/3 |
| Published single positives | 1.84× · 3/3 | 1.42× · 3/3 | 1.28× · 3/3 |
| All positive positions | 1.10× · 1/3 | 1.03× · 0/3 | 1.15× · 3/3 |
| Multiple positives | 1.33× · 3/3 | 1.37× · 3/3 | 1.12× · 3/3 |

Apple's Forte path tied the fused control by construction. The all-positions result varied with the input order. In the separate rotating-order diagnostic its control-to-candidate ratio was 1.00× on the M1 Max, 0.97× on the M2 Pro and 1.08× on EPYC. The fastest control can change with the CPU and compiler. In particular, the Linux polynomial result used AVX-512BW. It does not characterize all x86 processors. The cohorts informed the pilot choices, so these repeats measure stability on this corpus.

The maximum absolute probability error in these runs was 1.12 × 10⁻¹⁶ or less. All tested two-coordinate results matched the fused division control bit for bit. Using the compiler's stack reports, the largest single candidate frame was 4,256 bytes on the M1 Max and 4,192 on Linux. A frame excludes callees and is not a process memory limit.

The previous [M1 Max measurements](m1-max.json) and [implementation](https://github.com/Arithmology/Faqe/tree/29fb210/verification/answers) used the same win threshold. They passed two tasks. All candidate and control implementations in this experiment run on a classical CPU. These timings do not establish an advantage over every classical implementation or quantum hardware.

### Profile before and after

The [initial profiles](https://github.com/Arithmology/Faqe/actions/runs/50291002876) exposed two separate costs. Constructing the answer inputs ran five complete simulations, including archive scoring. In the native code, literal support intersection, byte packing, table initialization and control flow dominated different cohorts. Rotating the relabeled tables more than doubled the M1 Max candidate time in the first matched-call diagnostic.

The runner now consumes shared generators directly and loads only circuit metadata and QASM for Forte. With the previous wheel and a fixed Python hash seed, the ordered input bytes matched in every cohort. Sudoku now sorts shared digits so that process hash randomization cannot change clause order.

| M1 Max, cached inputs | 0.2.1 | 0.2.2 |
|---|---:|---:|
| Build and grade answer cohorts, median of seven | 727 ms | 93 ms |
| Peak traced bytes during that step | 12,373,432 | 1,679,500 |
| Full simulation replay, median of seven pairs | 516 ms | 458 ms |

The full replay includes generating cases, archive reads, controls and scoring. Across all 5,682 solver calls, the paired output check found no change. The revised wheel contains the shared generators. Native answer kernels remain a separate experiment in the checkout. Setup and native timing use different units and scopes.

## Reductions and controls

- **Backtracking** intersects one support set per clause and stops on an empty set. Widths up to six use one word. Seven to nine variables use 128 to 512 bits across registers. A missing third literal needs no table read. The candidate holds no array of residual clauses. Scalar search and two independent tiled controls grade up to 32 clauses with at most three literals. Every returned assignment must also pass the original clauses and, for Sudoku, the grid. An independent exhaustive check grades empty results.
- **Polynomial learning** extracts the singleton bits directly from a byte mask or reads a translated basis and cancels one shared phase. Without x86 bit extraction a single product routes four bytes without carries. Nonlinear coefficients depend only on subsets of their indices. AVX-512BW loads the degree-bounded subset and transforms four packed words in parallel. Other builds omit whole rows outside that set before transforming and masking. Controls use singleton reads, a packed gather, and full byte or [bitwise Boolean transforms](https://arxiv.org/abs/1905.08649).
- **Simon** handles explicit educational tables with 2–12 input bits and labels in the table range. AVX-512, AVX2 and NEON compare the label at zero with successive full vectors through size 512. The larger-table path uses [complementary subspaces](https://arxiv.org/abs/2104.14436). Store only the first subspace in a one-byte inverse map. Every possible shift has one low and one high part, so the second subspace only reads the map. Stop at the first collision. Controls use a direct scan, hashing and a 16-bit inverse map.
- **Amplitude estimation** returns the normalized probability. The default two-coordinate Apple kernel uses the same multiply, FMA and division as its control. It cannot count as a win. On x86 the candidate uses a correctly rounded shortcut for two adjacent norms and divides otherwise. Four independent reductions accumulate odd and even weights on 16-coordinate inputs. AVX2 with FMA preserves the scalar pairing. Controls use ordinary and fused accumulation. All methods face the decimal reference, with an additional bitwise comparison to fused division on four-coordinate states.
- **Group testing** uses the declared one-positive or multiple-positive contract once per batch for every method. One four-byte read recovers the first three singleton answers by multiplication. Each product byte is at most seven, so no carry can contaminate the selected byte. A miss leaves at most four items, resolved with one or two binary pools. Multiple positives use the packed coordinate projection. Controls include singleton queries, early termination and coded pools. A time win on the published inputs would not beat the single logical probe needed by early termination.

### Why the x86 shortcut preserves rounding

Let a be the rounded good-state weight and t the fused norm. The only binary64 numbers within 2⁻⁵³ of one are one and its predecessor. In the first case a/t equals a. In the second case the exact increment over a is a/(2⁵³−1). In units of the last place, for significand integer k, that is k/(2⁵³−1). For a normal weight it lies strictly above ½ and at most one. For a subnormal weight it lies below ½. The fused expression uses the increment a × 2⁻⁵³ × (1+2⁻⁵²), on the same side of both rounding boundaries. The last factor avoids a spurious halfway tie at powers of two. This argument assumes the default round-to-nearest mode and gradual underflow. The other norms use the original division. A wider first-order approximation passed the old tolerance but doubled the worst boundary error in a pilot. It was discarded.

## Reproduction and limits

Use the installed FAQE 0.2.2 wheel with the checkout and a little-endian host with a C++17 compiler supporting 128-bit integers and vector extensions.

```sh
python verification/discovery.py > discovery.json
python verification/answers/run.py > answers.json
python verification/answers/profiling.py dist/profile
```

The [discovery replay](../../docs/DISCOVERY.md) retains every original run and score. Only Simon and amplitude estimation have raw matching hardware measurements. Polynomial and group testing have narrower published results. Backtracking has no matching hardware record. The answer comparison times prepared inputs and excludes compilation, validation, transport and independent grading. No answer or archive score enters a native call. Run with `--rounds 1` for correctness or `--rounds 7` for a pilot.

Profiling supports Apple Silicon and Linux x86-64. It writes setup measurements, input fingerprints, program-counter samples, disassembly and compiler stack reports. Sampling runs separately from timing. The order diagnostic uses an equal number of native calls for both tests, either holding order fixed or cycling through up to 64 permutations. Its seven pairs are a sensitivity check outside the original 21-round rule. Sample counts show where execution was observed, without attributing individual hardware stalls.

The native solver handles only the supplied rows in order. It retains no history, allocates no heap storage and runs no retries or competing solvers. The largest explicit scratch structure is the 4,096-byte tag array. The harness limits a batch to 1,024 rows. Dense inputs still grow exponentially with width. Packed operations can cover unused lanes. These bounds exclude the inputs, output, test driver, static masks and compiler or library overhead. They make no claims about processor speculation or globally minimal work.

CI archives three fresh processes per platform and the independent profile. Each process checks 1,726 timed inputs, 1,251 additional cases and 612 normalization boundary cases. Any incorrect result fails CI. Timing is reported separately.
