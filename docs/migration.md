# FAQE migration

Replaying the 0.2.3 comparison.

[README](../README.md) · [Documentation](README.md) · [Guide](guide.md) · [Reference](reference.md)

The nine tasks below call the same Rust sources exercised by their standalone oracles and Kani harnesses. The [binding](../rust/lib.rs) uses PyO3 and forbids unsafe code in FAQE. Python owns the request validation, benchmark protocol and orchestration. The two existing MaxCut and lattice executables remain separate. The [exact-answer experiments](../verification/answers/README.md) remain separate from the installed solvers.

| Task | Migrated work | Independent comparison |
|---|---|---|
| [Knapsack](algorithms/knapsack.md) | Two-pass capacity repair | Every repaired proposal in 132 batches across 12 instances |
| [Spin](algorithms/spin.md) | Conjugate rotation blocks | Previous dense covariance calculation at all 38 times |
| [Nitrogen](algorithms/nitrogen.md) | Rank and select determinant strings | All 160 labels at each of 24 bonds and the PySCF energy benchmark |
| [RCS](algorithms/rcs.md) | Sparse permutation and tail | Every requested word, ordered draw, score and counter for 60 circuits |
| [Backtracking](algorithms/backtracking.md) | Causal walk response | Branch scores, probability, status, witnesses, node counts and 250 extra cases |
| [Polynomial learning](algorithms/polynomial_learning.md) | Boolean Möbius transform | Every coefficient and query count on 1,120 tables |
| [Simon](algorithms/simon.md) | Map uniform ranks onto allowed measurements | Ordered draws and decoded results for 22 records and 128 controls |
| [Amplitude estimation](algorithms/amplitude_estimation.md) | Fold the two phase distributions | Every bin, value and estimate for 137 inputs |
| [Group testing](algorithms/group_testing.md) | OR validation and inverse CDF | Items, completion and query counts on 4,202 calls |

## Run the comparison

Install the current wheel with the agent and test extras. From the repository root, extract the trusted reference revision to a separate directory. Keep BLAS single-threaded as in CI.

```sh
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 VECLIB_MAXIMUM_THREADS=1
base=$(mktemp -d)
git archive eeaed26dcf543536f29bee8924c504732695c840 src | tar -xf - -C "$base"
python verification/discovery.py > discovery.json
python verification/migration.py "$base/src" --scores verification/rcs-$(uname -m).json.gz > migration.json
```

The runner validates discrete outputs exactly and compares numerical results within 10⁻¹⁰. The existing discovery checks pin hardware scores and references. Seven randomized pairs measure elapsed and calling-thread CPU time on identical prepared inputs. The measured scope is the whole solver for discovery and spin, the changed repair or selection stage for knapsack and nitrogen, and the complete numerical sampler for RCS. The three archive summaries include separate end-to-end runs. Downloads, compilation and numerical tensor contraction are outside paired timings.

Peak allocation uses a separate tracemalloc pass. For the candidate, `accounted_bytes` adds the known bulk Rust buffers outside Python's allocator to the traced peak, conservatively treating them as simultaneous. Kernel contracts itemize the storage. This measures working buffers, excluding code pages, allocator metadata, compiler spill slots and untracked library workspaces. It is not a bound on total process RSS.

The comparison exits unsuccessfully if the candidate increases the measured working storage or the median CPU time of any measured stage. Inspect the raw pairs on contention or hardware changes. Wall time is recorded separately because it includes scheduling delays.

## Circuit scores

The two fixtures preserve the original 0.2.3 numerical score requests on the pinned [H2 circuits](../src/faqe/data/NOTICE.md). The [Apple Silicon fixture](../verification/rcs-arm64.json.gz) uses NumPy at 12–20 qubits and Metal at 24–32 on an M1 Max. The [Linux x86-64 fixture](../verification/rcs-x86_64.json.gz) uses [fresh NumPy contractions](https://github.com/Porismo/Faqe/actions/runs/50488036485) at every width. Floating-point differences between platforms can change the integer sampling stream even with identical seeds. Compare both versions against the same target's fixture. Each circuit has its original seed and 100 draws. The replay supplies a score only after asserting the requested word, rejects unused inputs and compares the entire output sequence. Hardware observations enter the report separately. The installed package never reads these fixtures.

The two 0.2.3 captures queried the same 48,497 words in the same order. Their numerical scores differed by up to 9.54 × 10⁻⁶. The resulting 6,000 ordered outputs differed at 84 positions across platforms. Within each fixture, both releases produced identical sequences and statistics. The corresponding mean linear XEB scores were 0.997060 on Apple Silicon and 0.991857 on Linux x86-64. The hardware mean was 0.767068.

To recompute the inputs, the [archive workflow](../.github/workflows/rcs.yml) runs the ten circuit indices independently on Linux x86-64. Alternatively run the following locally. At large widths CPU-only contraction can take hours.

```sh
for i in 0 1 2 3 4 5 6 7 8 9; do python verification/rcs_scores.py scores "$i" || exit 1; done
python verification/migration.py "$base/src" --scores scores --scores-only
python verification/rcs_scores.py pack scores replay.json.gz
```
