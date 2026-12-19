# Backtracking walk response

## Inputs

Two child responses of equal length T = 2ᵇ, b from 1 through 9, in native binary64 and an integer reflection weight w from 1 through 12. The [kernel](../../src/faqe/native/kernels/backtracking.rs) rejects inconsistent buffers or a nonpositive leading denominator. The caller builds the ordered decision graph and shares equivalent walk shapes.

## Guarantees

Let A = w(L + R). The first T coefficients of G satisfy

    (1 + z + (1 − z) A) G = 1 − z + (1 + z) A    modulo zᵀ.

The caller takes the triangularly weighted return probability and prefers the zero branch within 10⁻¹². A returned assignment is a witness. Failure to find one means unknown.

## Invariant

Before solving coefficient i, all lower coefficients satisfy their equations. Subtract the convolution of the known prefix and divide by the positive constant denominator. The output itself stores the solved prefix.

## Termination

The unsolved prefix shrinks by one per iteration. At most 512 coefficients and T(T−1)/2 products. The caller descends at most 12 variables.

## Storage

4,096 bytes of denominator scratch, two input spans and one output span of 8T bytes each, plus scalar locals. The decision graph and caches are outside the kernel and can grow exponentially with depth.

## Evidence

[Proof and oracle](../../verification/contracts/backtracking.rs) check both possible terminal signs for each child at two steps. Kani proves the unit-weight return, and the oracle covers all 12 weights. Dense reflection tests and a 250-instance differential check cover longer walks within 10⁻¹⁰. Run `faqe benchmark backtracking` for the Sudoku and CNF controls. There is no matching hardware archive.
