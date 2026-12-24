# Backtracking walk response

## Inputs

Two child responses of equal length T = 2ᵇ, b from 1 through 9, in native binary64 and an integer reflection weight w from 1 through 12. The [kernel](../../src/faqe/native/kernels/backtracking.rs) rejects inconsistent buffers or a nonpositive leading denominator. The caller builds the ordered decision graph and shares equivalent walk shapes.

## Guarantees

Let A = w(L + R). The first T coefficients of G satisfy

    (1 + z + (1 − z) A) G = 1 − z + (1 + z) A    modulo zᵀ.

The caller takes the triangularly weighted return probability and prefers the zero branch within 10⁻¹². The walk can miss a solution at finite precision.

If it finds none, `faqe solve` tries every assignment and returns the first that works. `status` is therefore always `found` or `none`, and `none` means that no assignment satisfies every clause. The probability and the branches in the answer describe the walk alone.

## Invariant

Before solving coefficient i, all lower coefficients satisfy their equations. Subtract the convolution of the known prefix and divide by the positive constant denominator. The output itself stores the solved prefix.

## Termination

The unsolved prefix shrinks by one per iteration. At most 512 coefficients and T(T−1)/2 products. The caller descends at most 12 variables and tries at most 4,096 assignments.

## Storage

4,096 bytes of denominator scratch, two input spans and one output span of 8T bytes each, plus scalar locals. The decision graph and caches are outside the kernel and can grow exponentially with depth.

## Evidence

[Proof and oracle](../../verification/contracts/backtracking.rs) check both possible terminal signs for each child at two steps. Kani proves the unit-weight return, and the oracle covers all 12 weights. Dense reflection tests and a 250-instance differential check cover longer walks within 10⁻¹⁰. Run `faqe benchmark backtracking` for the Sudoku and CNF controls, which score the walk alone. There is no matching hardware archive.

The [checker](../../verification/proof.py) tests a returned assignment against every clause. For `none` it tries every assignment itself. A [Rust test](../../tests/standalone.rs) does the same for 400 random formulas at one and two bits, where the walk misses many solutions.
