# MaxCut batch masks and local decisions

## Inputs

[The kernel](../../src/faqe/native/kernels/maxcut.rs) takes a remaining candidate count, three 64-bit masks of unsatisfied edges, and a byte W encoding sufficient edge subsets. The low-degree branch uses at most three incident edges. Missing edges have zero masks. Bit s of W denotes the nonempty three-bit subset s, with bit zero ignored.

## Guarantees

Lane k in 0 through 63 is active exactly when k is below the remaining count. Let B(k) be the incident edges marked unsatisfied in lane k. Flip k exactly when it is active and some s with W[s] set is contained in B(k). Empty batches produce no flips. The caller computes W from weighted gains and uses a separate scalar rule above degree three.

## Invariant

The intersection for a subset starts at the active mask. After each edge it contains exactly the active lanes satisfying all edges examined so far. The accumulated union contains all lanes matching any finished subset. Each subset and edge is consumed once.

## Termination

Clearing the lowest set bit decreases the population count by one. The outer loop consumes at most seven bits and the inner loop at most three per subset. Batch masking has no loop.

## Storage

The kernel holds a fixed three-word edge array (24 bytes), one byte of sufficient sets and scalar masks, counters and output. It allocates no heap storage. The graph, packed candidate matrix, neighbor lists and compiler spill slots are separate.

## Evidence

The [harness](../../verification/contracts/maxcut.rs) proves the predicate with Kani for every remaining count, edge mask, W and lane on the verification target. The unwind limit is nine including the scalar oracle. The executable test covers all 256 bytes, counts 0 through 65 and all eight edge patterns across the batch.

Run `faqe benchmark maxcut` for the [40 archived graphs](../METHODS.md). The benchmark scores raw samples. The native refinement option also uses the flip kernel. The proof starts at the supplied W. It excludes floating-point rule construction, search convergence, sampling quality and global optimality.
