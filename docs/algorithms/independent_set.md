# Independent set on the archived king lattice

## Inputs

[Repair](../../src/faqe/native/kernels/independent_set.rs) receives availability A and proposal P as two arrays of 18 unsigned 16-bit words. Bits 0 through 10 are rows. Higher bits and proposals outside A have no effect. Any two distinct sites at Chebyshev distance one conflict.

## Guarantees

Visit A ∩ P first and A ∖ P second, in ascending (column, row) order within each pass. Accept a vertex exactly when it has no accepted neighbor. The result S is a subset of A, independent and **maximal**. Every vertex of A ∖ S touches S. A maximum cardinality guarantee would be false. On a full 3 × 3 board a proposed center gives one vertex while four corners fit.

## Invariant

At each column boundary, blocked column c + 1 contains the closed neighborhoods of all earlier picks in column c or an adjacent column. Within a column, choosing the lowest available bit removes it and its vertical neighbors. Union distributes over the shifts, so one update per column suffices. Blocking only grows. Every rejected vertex remains covered.

## Termination

Two passes visit 18 columns each. The remaining mask strictly decreases on a pick and loses at least one of 11 bits. A site belongs to exactly one pass, so at most 198 picks occur. Empty masks require no picks.

## Storage

The repair kernel uses 20 padded u16 words (40 bytes) of scratch, 18 u16 words (36 bytes) of output and scalar locals. It allocates no heap storage. This accounting excludes archive loading, graph construction, sampling, the separate optimum calculation and compiler spill slots.

## Evidence

The [harness](../../verification/contracts/independent_set.rs) proves subset, independence and exact greedy order with Kani for every pair of full board masks, including padding. Every rejected proposal must have a selected proposal earlier in the order. Every other rejection must have a previously selected neighbor. These witnesses also establish maximality. A second proof compares a column to a scalar scan. The unwind limits are 20 and 12 with unwinding assertions enabled. A coordinate oracle checks order on all 786,432 pairs of 3 × 3 masks at three placements and on full-size cases.

Run `faqe benchmark independent_set` for the [archived comparison](../METHODS.md). The proofs cover repair only. The Python general-graph solver, the proposal distribution and the exact optimum are outside their scope.
