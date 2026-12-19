# Spin magnetization

## Inputs

Even chains of 2–256 spins, initial all-up state, periodic boundary and transverse field 0.2. The public interface validates 1–4,096 times from 0 to 10⁶. The [kernel](../../src/faqe/native/kernels/spin.rs) rejects unsupported sizes or mismatched output storage.

## Guarantees

Return mean longitudinal magnetization in the rotated basis at each requested time. For k = (2j+1)π/n, let x = 0.4 − 2 cos(k), y = 2 sin(k), E² = x² + y². A rotation block contributes cos²(Et) + (x² − y²) sin²(Et)/E². E is strictly positive. At t = 0 every block contributes one.

## Invariant

Conjugate modes k and 2π−k have identical contributions. The partial sum after j blocks accounts for j distinct pairs. Dividing by n/2 yields the full mean. This factorization depends on the specified Hamiltonian and sector.

## Termination

At most 128 blocks and one traversal of the supplied time grid per block. The number of unvisited blocks and remaining time points decrease in their respective loops.

## Storage

Scalar kernel state and two caller-owned binary64 spans of at most 32,768 bytes each. The dense rotation matrix is eliminated.

## Evidence

[Proof and oracle](../../verification/contracts/spin.rs) prove exact pairing of all supported momentum indices and check the numerical result against the full momentum sum. This sum is algebraically related to the solver. The previous dense covariance implementation supplies an independent check within 10⁻¹⁰ on the archive. Run `faqe benchmark spin` for the 38 H2 times. No floating-point error bound is claimed for arbitrary times.
