# Folded amplitude estimation

## Inputs

A nonzero real state of 2 to 4,096 amplitudes with power-of-two length and distinct valid good indices. The caller rejects invalid inputs. It computes the phase coordinate t = N atan2(good norm, bad norm)/π, with N = 2ᵇ and b from 1 to 12.

## Guarantees

For each k from 0 to N/2, return sin²(πk/N) and its folded phase mass. An off-grid bin contributes [sin(π(t−round(t))) / (N sin(π(t−k)/N))]². Fold N−k into interior bins. A distance below 10⁻¹⁴ from an integer gives a single unit mass. The estimate is the value with the largest mass, and the earliest maximum wins.

`error_bound` is π/2ᵇ⁺¹. The estimate is never further than this from the exact probability p.

## Invariant

Each phase index belongs to exactly one reflected pair or a singleton endpoint. The [kernel](../../src/faqe/native/kernels/amplitude_estimation.rs) counts each member once.

## Termination

N/2 + 1 bins, at most 2,049. Each bin has at most two contributions, independent of the number of Grover steps.

## Storage

Scalar kernel scratch. The caller holds input amplitudes, the good-index set and two returned lists of N/2 + 1 floats. No Fourier matrix is materialized.

## Error bound

The mass at an interior value v is proportional to (p + v − 2pv)/(p − v)², which falls as v moves away from p on either side. An end value has half of that. So only the two values around p can have the largest mass, and the error is largest where the estimate changes from one of them to the other. We located that point between all neighbors for every b from 1 to 12. The largest error was 0.9999999 of the bound.

## Evidence

[Proof and oracle](../../verification/contracts/amplitude_estimation.rs) establish unique folding for all supported sizes and compare off-grid mass with a direct complex sum. Kani proves the index partition. Floating-point evaluation is checked independently by inverse-QFT and FFT tests within 10⁻¹¹. Run `faqe benchmark amplitude_estimation` for the Forte records and off-grid controls.

The [checker](../../verification/proof.py) computes p from the request with exact fractions and the distribution with 50 digits. It fails if the estimate is further from p than `error_bound`. A [Rust test](../../tests/standalone.rs) closes in on the points with the largest error for every b.
