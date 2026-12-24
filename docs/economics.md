# FAQE economics

Six workloads with measured quality and modeled compute costs.

[README](../README.md) · [Documentation](README.md) · [Guide](guide.md) · [Reference](reference.md)

17 December 2026 · USD · Apple M1 Max · No hardware orders placed

One local device-hour is valued at **$1** for this scenario. The last column estimates how many QPU dollars buy the workload volume of $1 locally. It scales inversely with the assumed local hourly rate. The archives supply measurements, not matched invoices. Differences in algorithm, quality and hardware prevent a like-for-like economic advantage claim.

| Task | Comparison unit | Local score | Hardware score | Local $/unit | QPU $/unit | Local units/$ | QPU units/$ | QPU $ per local $ |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| MaxCut | 1 graph, 4,096 candidates | 99.39% | 90.12% | 3.93e-06 | 4.90–5.49 | 254,141 | 0.182–0.204 | 1,246,290–1,396,189 |
| Independent set | 1 loaded array | 86.97% | 88.73% | 9.11e-09 | 0.0103–0.31 | 109,744,992 | 3.23–97.09 | 1,130,373–34,020,948 |
| Knapsack | 1 instance, 1,000 candidates | 98.83% | 99.04% | 4.95e-06 | 3.62–3.76 | 201,937 | 0.266–0.277 | 730,203–759,282 |
| Spin | 38 times, 100 shots each | 2.42e-16 | 0.03638 | 7.98e-07 | 25,383 | 1,253,645 | 3.94e-05 | 31,821,280,275 |
| Nitrogen | 1 geometry, 100,000 hardware shots | 93.85 | 12.25 | 0.000131 | 44.80–59.20 | 7,613 | 0.0169–0.0223 | 341,079–450,712 |
| Random circuits | 1 circuit, 100 shots | 0.9971 | 0.7671 | 0.00246 | 457 | 406 | 0.00219 | 185,370 |

## How to read the estimates

The first five rows reuse the measured local solver timings from the earlier six-task study. RCS uses the latest 60 runs, averaged equally. Solver timings exclude installation, audit and data acquisition. They include local preparation, computation and the scored methods' ordinary output handling. Other work was running on the machine. At $0.50 per local hour the local cost halves and local throughput per dollar doubles. The prices below exclude free grants, queueing, storage, and hybrid postprocessing.

- [MaxCut](https://github.com/Quantum-Working-Groups/QAOA-Parameter-Setting/tree/259ed97dec09e496ea109fce61eeffc4e8e65dec) averages the best cut's position in the published range over 40 graphs. [Independent set](https://doi.org/10.6084/m9.figshare.23828004.v1) and [knapsack](https://github.com/SMU-Quantum/quantum-optimization-benchmarks/tree/main/research_benchmark/research_benchmark/results_hardware/mkp/mkp_qaoa) use fractions of optimum after identical repair. Higher is better. A simple greedy fill reached 95.98% on independent set. Random starts with repair reached 99.04% on knapsack. The primary parity sampler uses different circuits from the hardware solvers.
- [IBM pricing](https://www.ibm.com/quantum/products) starts at $96 per QPU minute. [IBM's workload model](https://quantum.cloud.ibm.com/docs/en/ibm-quantum-compute/estimate-job-run-time) gives a scenario of two seconds of overhead per sub-job plus 250 microseconds of reset time and an assumed 10–100 microseconds of circuit time per shot. We model one sub-job per unit and continuous time before any rounding. Knapsack prices only the selected evaluation, excluding the 49–63 evaluations used to select it. [Nitrogen](https://arxiv.org/abs/2405.05068) uses 100,000 hardware shots per geometry. Error is measured in millihartree, lower is better. Our 25,600-configuration method and IBM's hybrid 4M space differ. Pricing excludes the classical diagonalization on the QPU side. The ranges are sensitivity scenarios, not billing bounds.
- KAIST's experimental apparatus has no matched tariff. [Amazon Braket's QuEra](https://aws.amazon.com/braket/pricing/) is an analog proxy at $0.30 per task and $0.01 per shot. The lower scenario amortizes over 1,000 shots of the same program. The upper uses one shot per distinct task. Random loading, atom layout and hardware constraints prevent an exact reproduction price.
- [Azure's H2 credit formula](https://learn.microsoft.com/en-us/azure/quantum/pricing) gives 5 + shots × (single-qubit gates + 10 × two-qubit gates + 5 × preparation and readout operations) / 5,000 per job. I allocated the $125,000 standard subscription to its 10,000 priority credits, or $12.50 per credit. This ignores other included benefits. Actual pay-as-you-go prices require a quote. [Spin](https://github.com/Quantinuum/quantinuum-hardware-h2-benchmark/blob/d422a716977899d7d6603c9efadb44e89e495125/tfim/TFIM%20data%20and%20analysis.ipynb) uses 38 jobs, 220 total steps and assumes 32 single and 32 two-qubit gates per step plus 64 basis rotations per circuit. The score is mean absolute magnetization error, lower is better. Local covariance evolution computes the expectation directly.
- [Random circuit sampling](https://github.com/Quantinuum/quantinuum-hardware-h2-benchmark/tree/d422a716977899d7d6603c9efadb44e89e495125/random_circuit_sampling) uses the average compiled QASM count over 60 circuits, including preparation and readout per qubit. Linear XEB is higher for samples concentrated on more probable ideal strings. Our numerical sampler caps the sampling weights at 8. This differs from noisy hardware sampling. The average hides substantial width dependence.

| Qubits | Local XEB | H2 XEB | Local seconds | Local USD | H2 credits | H2 allocated USD |
|---:|---:|---:|---:|---:|---:|---:|
| 12 | 1.062936 | 0.953249 | 0.067 | 1.87222e-05 | 20.582 | 257.28 |
| 16 | 0.930536 | 0.790252 | 0.134 | 3.72469e-05 | 26.270 | 328.38 |
| 20 | 0.997316 | 0.804896 | 1.674 | 0.000464905 | 32.908 | 411.35 |
| 24 | 0.987274 | 0.748561 | 5.425 | 0.00150683 | 39.774 | 497.18 |
| 28 | 1.015490 | 0.712548 | 7.898 | 0.00219379 | 46.406 | 580.07 |
| 32 | 0.988812 | 0.592899 | 38.022 | 0.0105618 | 53.290 | 666.12 |
