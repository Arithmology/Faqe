# FAQE comparison

What a laptop reproduced, task by task.

[README](../README.md) · [Documentation](README.md) · [Guide](guide.md) · [Reference](reference.md)

17 December 2026 · Apple M1 Max · All quantum comparisons use archived observations.

## Quality

| Task and measure | Classical reference | FAQE | Quantum archive |
|---|---:|---:|---:|
| MaxCut · published cut range | 100% | 99.39% | 90.12% |
| Independent set · fraction of optimum | 100% | 86.97% | 88.73% |
| Knapsack · fraction of optimum | 100% | 98.83% | 99.04% |
| Spin · error relative to saturation ↓ | 0% | ≈0% | 3.64% |
| Nitrogen · correlation energy recovered | 100% | 86.05% | 97.84% |
| Random circuits · linear XEB × 100 | 100.36% | 99.71% | 76.71% |

The first five classical references are exact within the respective models. The circuit reference is a numerical full-state simulation. XEB measures concentration on high-probability strings and can exceed 100%. A higher score does not establish a closer distribution. The rows have different units and cannot be averaged.

## Estimated USD per run

| Workload unit | Classical reference | FAQE | Quantum scenario |
|---|---:|---:|---:|
| MaxCut · one graph | $0.00000233 | $0.00000393 | $4.90–5.49 |
| Independent set · one array | $0.0000000184 | $0.00000000911 | $0.0103–0.31 |
| Knapsack · one instance | $0.0000306 | $0.00000495 | $3.62–3.76 |
| Spin · 38 time points | $0.00000000617 | $0.000000798 | $25,383 |
| Nitrogen · one geometry at 1.10 Å | $0.0303 | $0.0000681 | $44.80–59.20 |
| Random circuits · 100 draws | $0.00178 | $0.00246 | $457 |

Both local columns use measured wall seconds divided by 3,600 at $1/device-hour. Economically, classical algorithms are the relevant alternative. Exact elimination matched all 40 MaxCut maxima at a lower median cost. Since 0.3.4 `faqe solve` includes it and reaches 100% on these graphs. Since 0.3.5 it also reaches 100% on the independent set arrays and the knapsack instances. The FAQE column keeps the samples without an exact search. The analytic spin curve was about 129 times cheaper than covariance evolution. Independent-set greedy fill scored 95.98%. Uniform knapsack guesses with repair scored 99.04%.

The price scenarios in [the costing notes](economics.md) use [IBM](https://www.ibm.com/quantum/products), a [QuEra proxy](https://aws.amazon.com/braket/pricing/) for KAIST and an [H2 subscription allocation](https://learn.microsoft.com/en-us/azure/quantum/pricing) for spin and circuits. They exclude grants, queueing and hybrid CPU work. No matched invoices or equal-quality cost comparison are available.

## Measurement details

Graph and knapsack times are per-instance medians, including local preparation. The reference algorithms are minimum-degree variable elimination and HiGHS integer programming. MaxCut reference costs vary with graph width. Its mean cost was $0.00000893. The independent-set reference uses exact dynamic programming over 11-bit columns. Total time is divided by the number of nonempty arrays. The spin baseline uses the analytic momentum sum. Spin error is mean absolute deviation divided by saturated magnetization of one.

Nitrogen quality averages (HF − method) / (HF − FCI) over 24 geometries. Mean absolute errors were 93.85 and 12.25 millihartree, respectively. We timed full CI only at 1.10 Å. At this point the direct solver matched −109.09636143 hartree in 109.08 seconds. FAQE took 0.2453 seconds and recovered 94.08% versus 98.07% for IBM. The FAQE median across all geometries is $0.000131. The quantum estimate covers the hardware portion of the hybrid calculation.

Random circuit costs are means across the same 60 circuits. See [per-circuit measurements](comparison.csv). The original study used independent double-precision scoring for local samples up to 24 qubits. Checks at 28 and 32 qubits covered one independent sampled word per circuit and the archived hardware words. Local timings come from separate runs on a shared machine and include different degrees of interpreter and process overhead. They characterize these implementations, without establishing world-record performance.
