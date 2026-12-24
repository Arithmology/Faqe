# Spin magnetization

## Inputs

Even chains of 2–256 spins, initial all-up state, periodic boundary and transverse field 0.2. The public interface validates 1–4,096 times from 0 to 10⁶. The [kernel](../../src/faqe/native/kernels/spin.rs) rejects unsupported sizes or mismatched output storage.

## Guarantees

Return mean longitudinal magnetization in the rotated basis at each requested time. For k = (2j+1)π/n, let x = 0.4 − 2 cos(k), y = 2 sin(k), E² = x² + y². A rotation block contributes cos²(Et) + (x² − y²) sin²(Et)/E². E is strictly positive. At t = 0 every block contributes one.

`error_bound` is (1 + T) 2⁻⁴⁶, where T is the largest requested time. No returned value is further than this from the exact mean.

## Invariant

Conjugate modes k and 2π−k have identical contributions. The partial sum after j blocks accounts for j distinct pairs. Dividing by n/2 yields the full mean. This factorization depends on the specified Hamiltonian and sector.

## Termination

At most 128 blocks and one traversal of the supplied time grid per block. The number of unvisited blocks and remaining time points decrease in their respective loops.

## Storage

Scalar kernel state and two caller-owned binary64 spans of at most 32,768 bytes each. The dense rotation matrix is eliminated.

## Error bound

Let u = 2⁻⁵³. Assume that sin, cos and sqrt are accurate to one unit in the last place. To first order, the computed E is then off by at most 13u and the phase Et by at most 15Tu. A block changes at most twice as fast as its phase, so this moves the mean by at most 30Tu. All other errors add up to at most 92u, mostly from summing 128 blocks. The total (92 + 30T)u is less than 128(1 + T)u, which is the bound. These are the largest values over every block of every supported chain.

## Evidence

[Proof and oracle](../../verification/contracts/spin.rs) prove exact pairing of all supported momentum indices and check the numerical result against the full momentum sum. This sum is algebraically related to the solver. The previous dense covariance implementation supplies an independent check within 10⁻¹⁰ on the archive. Run `faqe benchmark spin` for the 38 H2 times.

The [checker](../../verification/proof.py) computes every value of an answer again with 50 digits and fails if one is off by more than `error_bound`. [Its tests](../../tests/test_proof.py) compare this calculation with the full state of up to eight spins. In a survey of random requests the largest error was 4 × 10⁻¹⁰ near t = 10⁶, where the bound is 1.4 × 10⁻⁸.
