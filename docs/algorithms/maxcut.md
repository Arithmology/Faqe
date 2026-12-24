# MaxCut refinement and exact elimination

## Inputs

[The kernel](../../src/faqe/native/kernels/maxcut.rs) has a flip rule and an elimination step. The flip rule takes a remaining candidate count, three 64-bit masks of unsatisfied edges, and a byte W encoding sufficient edge subsets. The low-degree branch uses at most three incident edges. Missing edges have zero masks. Bit s of W denotes the nonempty three-bit subset s, with bit zero ignored.

The elimination step takes one vertex v, its gain, the integer weights of its edges to at most 22 remaining neighbors, and the tables that depend on v. The gain counts when v is on side one and is zero for MaxCut. A table holds the largest total of some edges and gains for every choice of sides of the vertices they still touch. All entries are 128-bit integers. The caller guarantees that no sum overflows.

## Guarantees

Lane k in 0 through 63 is active exactly when k is below the remaining count. Let B(k) be the incident edges marked unsatisfied in lane k. Flip k exactly when it is active and some s with W[s] set is contained in B(k). Empty batches produce no flips. The caller computes W from weighted gains and uses a separate floating-point rule above degree three.

The elimination step returns a table over the remaining neighbors of v. Every entry is the larger of two totals, one for each side of v, over its gain, edges and tables. One bit per entry records which side gives it.

## Invariant

The intersection for a subset starts at the active mask. After each edge it contains exactly the active lanes satisfying all edges examined so far. The accumulated union contains all lanes matching any finished subset. Each subset and edge is consumed once.

A Gray code visits every choice of sides for the remaining neighbors and moves one neighbor at a time. The weight crossing the cut and the position in every table always match the current choice. Each edge, gain and table is used once in the whole elimination, so the number left after the last vertex is the exact weight of the largest cut. [Independent sets](independent_set.md) use the gains as well. This holds for every order. The order only sets the cost.

## Termination

Clearing the lowest set bit decreases the population count by one. The outer loop consumes at most seven bits and the inner loop at most three per subset. Batch masking has no loop.

The caller refines a batch in passes over the vertices in index order, returning to a lane only after a neighbor has flipped in it. It flips a vertex when the gain exceeds 10⁻¹² times the total absolute weight at that vertex. This slack covers the rounding in the sum up to degree 9,000, so each flip raises the exact cut and no state repeats. Arbitrary weights can still require very many flips. Refinement therefore stops after 100 passes. Every candidate is then a valid cut, but a single flip may still improve it.

With k remaining neighbors the elimination step visits 2ᵏ choices. The [caller](../../rust/optimization/exact.rs) removes the vertex whose neighbors lack the fewest edges among themselves, then the one with the fewest neighbors, then the lowest index. It returns no proof if all tables together exceed 2²³ entries or if the search would read and write more than 2²⁵ of them. It also returns none if the weights span more than 73 powers of two or their exact sum could overflow.

## Storage

The kernel holds a fixed three-word edge array (24 bytes), one byte of sufficient sets and scalar masks, counters and output. It allocates no heap storage. The graph, packed candidate matrix, neighbor lists, one word of pending lanes per vertex and compiler spill slots are separate.

The elimination step allocates nothing either. The caller's tables take 16 bytes per entry, at most 128 MiB, plus one bit per entry for the sides.

## Evidence

The [harness](../../verification/contracts/maxcut.rs) proves the predicate with Kani for every remaining count, edge mask, W and lane on the verification target. The unwind limit is nine including the scalar oracle. The executable test covers all 256 bytes, counts 0 through 65 and all eight edge patterns across the batch.

For the elimination step, Kani covers a vertex with two remaining neighbors and one table that depends on both, either or neither of them, for all 8-bit weights, entries and gains. The executable test compares up to seven neighbors and three tables with the definition.

Run `faqe benchmark maxcut` for the [40 archived graphs](../METHODS.md). The benchmark scores raw samples. `faqe solve` refines every sample with the flip kernel unless the request sets `refine` to false. It keeps the raw answer unless refinement finds a larger cut. A [Rust test](../../src/faqe/native/baseline.rs) compares packed refinement with a search of one candidate at a time. The [release audit](../STANDALONE.md) compares refined answers with the 0.2.4 engine. These Kani proofs cover the two kernel functions. They exclude floating-point rule construction, search convergence, sampling quality and the code that calls the elimination step.

The `proof` in an answer is separate from Kani and does not depend on it. Weights are binary floating-point numbers, so each is an integer times a power of two and every sum is exact. FAQE keeps the sampled answer if it is already a largest cut and otherwise returns the one found by elimination. The [checker](../../verification/proof.py) repeats the elimination in the given order with Python integers and shares no code with FAQE. It fails if any cut weighs more than the answer. [Its tests](../../tests/test_proof.py) try every cut of small graphs. A [Rust test](../../tests/standalone.rs) compares FAQE's answers with every cut of graphs up to 12 vertices. The benchmark proves all 40 published maxima on every run.
