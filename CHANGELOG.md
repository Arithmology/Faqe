# FAQE changelog

What changed, newest first. Dates are those of the merge.

[README](README.md) · [Documentation](docs/README.md) · [Contributing](CONTRIBUTING.md)

## 0.3.8

### 2026-12-24

- `independent_set` finds larger sets on graphs that are out of reach for a proof. On the [published graph](docs/claims.md) R_1000_005_1 it finds 115 vertices where 0.3.7 found 109. Such a graph takes up to a second longer ([#26](https://github.com/Porismo/Faqe/pull/26)).

## 0.3.7

### 2026-12-24

- `maxcut` finds larger cuts on graphs that are out of reach for a proof. It now reaches the best cuts published from IBM hardware on [three graphs](https://arxiv.org/abs/2406.01743) with 120 and 156 vertices, where 0.3.6 was one short on two. Such a graph takes up to half a second longer ([#23](https://github.com/Porismo/Faqe/pull/23)).
- FAQE judged 82 more [published results](docs/claims.md) from quantum hardware. 53 come from submissions that QOBLIB had not accepted yet and 29 from two neutral-atom machines. 64 are best possible and 18 are beaten ([#22](https://github.com/Porismo/Faqe/pull/22)).
- A download that a busy server refuses is tried up to three more times ([#24](https://github.com/Porismo/Faqe/pull/24)).
- [The guide](docs/guide.md#install-a-prebuilt-binary) installs the programs from the latest release, which needs no GitHub account ([#24](https://github.com/Porismo/Faqe/pull/24)).

## 0.3.6

### 2026-12-24

- `faqe judge` rules on an answer that someone else claims to a `maxcut`, `independent_set` or `knapsack` problem. [The checker](verification/proof.py) confirms its verdict without FAQE ([#20](https://github.com/Porismo/Faqe/pull/20)).
- FAQE judged [70 published results](docs/claims.md) from quantum hardware. 56 are best possible and 14 are beaten ([#20](https://github.com/Porismo/Faqe/pull/20)).
- `independent_set` proves its answers on many dense graphs that used to be out of reach, and finds larger sets on those it cannot prove ([#20](https://github.com/Porismo/Faqe/pull/20)).

## 0.3.5

### 2026-12-24

- [One checker](verification/proof.py) confirms the answers of nine tasks without FAQE, all but `nitrogen` and `rcs` ([#19](https://github.com/Porismo/Faqe/pull/19)).
- `independent_set` and `knapsack` find a best answer and return a proof when the problem is within reach. `spin` and `amplitude_estimation` return an `error_bound`. `backtracking` settles every formula, so its `status` is `found` or `none` and no longer `unknown` ([#19](https://github.com/Porismo/Faqe/pull/19)).

## 0.3.4

### 2026-12-24

- MaxCut finds the largest cut of every graph within reach and returns a proof. [A checker](verification/proof.py) confirms it without FAQE ([#17](https://github.com/Porismo/Faqe/pull/17)).

## 0.3.3

### 2026-12-24

- MaxCut improves every sampled cut by flipping single vertices. Set `"refine": false` in a request to get the raw samples ([#15](https://github.com/Porismo/Faqe/pull/15)).
- The project is available under the [MIT License](LICENSE).
- The project now lives at [github.com/Porismo/Faqe](https://github.com/Porismo/Faqe). GitHub redirects the old address.
- The README, the documentation and this changelog follow the structure shared by every Porismo project.
- `examples/cut.json` is the request behind the demonstration in the README.

## 0.3.2

### 2026-12-19

- Random circuit sampling on 32 qubits factors out copied parity bits ([#12](https://github.com/Porismo/Faqe/pull/12)).

## 0.3.1

### 2026-12-19

- Random circuit sampling contracts the pinned H2 circuits from their gates in Rust, with bounded tensor caches ([#11](https://github.com/Porismo/Faqe/pull/11)).

## 0.3.0

### 2026-12-19

- All eleven solvers, the command line and the MCP server run as one standalone Rust program. Python is needed only to verify against earlier releases ([#10](https://github.com/Porismo/Faqe/pull/10)).

## 0.2

### 2026-12-19

- 0.2.4 moves nine production kernels to portable Rust, each with an independent oracle and Kani proofs ([#9](https://github.com/Porismo/Faqe/pull/9)).
- 0.2.3 makes portable contracts a requirement for every new algorithm ([#8](https://github.com/Porismo/Faqe/pull/8)).

### 2026-12-18

- 0.2.2 benchmarks exact application answers against native classical controls and speeds up their paths on ARM64 and x86-64 ([#4](https://github.com/Porismo/Faqe/pull/4) to [#7](https://github.com/Porismo/Faqe/pull/7)).
- 0.2.1 factors the five discovery solvers and gives every algorithm the same verification ([#3](https://github.com/Porismo/Faqe/pull/3)).
- 0.2.0 adds five discovery tasks: backtracking, polynomial learning, Simon's problem, amplitude estimation and group testing ([#2](https://github.com/Porismo/Faqe/pull/2)).

## 0.1

### 2026-12-17

- Six classical solvers with quantum benchmarks and an MCP interface ([#1](https://github.com/Porismo/Faqe/pull/1)).
