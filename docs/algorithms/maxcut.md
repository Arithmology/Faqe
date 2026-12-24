# MaxCut batch masks and local decisions

## Inputs

[The kernel](../../src/faqe/native/kernels/maxcut.rs) takes a remaining candidate count, three 64-bit masks of unsatisfied edges, and a byte W encoding sufficient edge subsets. The low-degree branch uses at most three incident edges. Missing edges have zero masks. Bit s of W denotes the nonempty three-bit subset s, with bit zero ignored.

## Guarantees

Lane k in 0 through 63 is active exactly when k is below the remaining count. Let B(k) be the incident edges marked unsatisfied in lane k. Flip k exactly when it is active and some s with W[s] set is contained in B(k). Empty batches produce no flips. The caller computes W from weighted gains and uses a separate floating-point rule above degree three.

## Invariant

The intersection for a subset starts at the active mask. After each edge it contains exactly the active lanes satisfying all edges examined so far. The accumulated union contains all lanes matching any finished subset. Each subset and edge is consumed once.

## Termination

Clearing the lowest set bit decreases the population count by one. The outer loop consumes at most seven bits and the inner loop at most three per subset. Batch masking has no loop.

The caller refines a batch in passes over the vertices in index order, returning to a lane only after a neighbor has flipped in it. It flips a vertex when the gain exceeds 10⁻¹² times the total absolute weight at that vertex. This slack covers the rounding in the sum up to degree 9,000, so each flip raises the exact cut and no state repeats. Arbitrary weights can still require very many flips. Refinement therefore stops after 100 passes. Every candidate is then a valid cut, but a single flip may still improve it.

## Storage

The kernel holds a fixed three-word edge array (24 bytes), one byte of sufficient sets and scalar masks, counters and output. It allocates no heap storage. The graph, packed candidate matrix, neighbor lists, one word of pending lanes per vertex and compiler spill slots are separate.

## Evidence

The [harness](../../verification/contracts/maxcut.rs) proves the predicate with Kani for every remaining count, edge mask, W and lane on the verification target. The unwind limit is nine including the scalar oracle. The executable test covers all 256 bytes, counts 0 through 65 and all eight edge patterns across the batch.

Run `faqe benchmark maxcut` for the [40 archived graphs](../METHODS.md). The benchmark scores raw samples. `faqe solve` refines every sample with the flip kernel unless the request sets `refine` to false. It keeps the raw answer unless refinement finds a larger cut. A [Rust test](../../src/faqe/native/baseline.rs) compares packed refinement with a search of one candidate at a time. The [release audit](../STANDALONE.md) compares refined answers with the 0.2.4 engine. The proof starts at the supplied W. It excludes floating-point rule construction, search convergence, sampling quality and global optimality.
