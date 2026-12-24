# MaxCut refinement, exact elimination and annealing

## Inputs

[The kernel](../../src/faqe/native/kernels/maxcut.rs) has a flip rule, an elimination step and annealing steps. The flip rule takes a remaining candidate count, three 64-bit masks of unsatisfied edges, and a byte W encoding sufficient edge subsets. The low-degree branch uses at most three incident edges. Missing edges have zero masks. Bit s of W denotes the nonempty three-bit subset s, with bit zero ignored.

The elimination step takes one vertex v, its gain, the integer weights of its edges to at most 22 remaining neighbors, and the tables that depend on v. The gain counts when v is on side one and is zero for MaxCut. A table holds the largest total of some edges and gains for every choice of sides of the vertices they still touch. All entries are 128-bit integers. The caller guarantees that no sum overflows.

The annealing steps take the neighbors of every vertex with integer weights, a side for every vertex and the gain of every vertex, which is what moving that vertex alone adds to the cut. One step moves a vertex. Another merges two cuts of the same graph and gets a list with room for every vertex. The caller guarantees that the gains are exact and that no sum overflows.

## Guarantees

Lane k in 0 through 63 is active exactly when k is below the remaining count. Let B(k) be the incident edges marked unsatisfied in lane k. Flip k exactly when it is active and some s with W[s] set is contained in B(k). Empty batches produce no flips. The caller computes W from weighted gains and uses a separate floating-point rule above degree three.

The elimination step returns a table over the remaining neighbors of v. Every entry is the larger of two totals, one for each side of v, over its gain, edges and tables. One bit per entry records which side gives it.

Moving a vertex changes the cut by the gain of that vertex and keeps every gain exact. Merging gives each vertex one of its two sides, keeps every gain exact and returns a cut at least as large as both.

`faqe solve` replaces its answer only by a larger cut. Unless `proof` is null, no cut is larger.

## Invariant

The intersection for a subset starts at the active mask. After each edge it contains exactly the active lanes satisfying all edges examined so far. The accumulated union contains all lanes matching any finished subset. Each subset and edge is consumed once.

A Gray code visits every choice of sides for the remaining neighbors and moves one neighbor at a time. The weight crossing the cut and the position in every table always match the current choice. Each edge, gain and table is used once in the whole elimination, so the number left after the last vertex is the exact weight of the largest cut. [Independent sets](independent_set.md) use the gains as well. This holds for every order. The order only sets the cost.

When a vertex moves, the edges to its old side begin to cross and the others stop. So its own gain changes sign, and the gain of each neighbor changes by twice the weight of their edge.

Merging looks at the vertices whose sides differ between the two cuts. Two connected sets of them share no edge, so their effects on the cut add up and each set can be judged alone. The step moves a set back one vertex at a time and adds up the gains. If that enlarges the cut, the set stays back. Otherwise it moves forward again.

## Termination

Clearing the lowest set bit decreases the population count by one. The outer loop consumes at most seven bits and the inner loop at most three per subset. Batch masking has no loop.

The caller refines a batch in passes over the vertices in index order, returning to a lane only after a neighbor has flipped in it. It flips a vertex when the gain exceeds 10⁻¹² times the total absolute weight at that vertex. This slack covers the rounding in the sum up to degree 9,000, so each flip raises the exact cut and no state repeats. Arbitrary weights can still require very many flips. Refinement therefore stops after 100 passes. Every candidate is then a valid cut, but a single flip may still improve it.

With k remaining neighbors the elimination step visits 2ᵏ choices. The [caller](../../rust/optimization/exact.rs) removes the vertex whose neighbors lack the fewest edges among themselves, then the one with the fewest neighbors, then the lowest index. It returns no proof if all tables together exceed 2²³ entries or if the search would read and write more than 2²⁵ of them. It also returns none if the weights span more than 73 powers of two or their exact sum could overflow.

Without a proof, the [caller](../../rust/optimization/anneal.rs) goes on from the refined answer with simulated annealing. It offers every vertex a move in turn. Moves that do not lose weight are always made, and a loss is accepted with a chance of about 2 to the power of −loss / temperature. The temperature falls through 256 values in equal ratios. The first cooling is long. Then 48 short ones start from random temperatures in the hotter half, and merging keeps what each of them improved. At the end of a cooling only moves that gain are made, until there are none or the work has doubled.

One unit of work is a vertex looked at or a neighbor updated. A short cooling takes 2²¹ units, or 1,024 for each vertex and edge if that is less. The first cooling takes 16 times as many, so all of them together plan for at most 2²⁷ units and take about twice that at worst. Merging moves every changed vertex back once and forward at most once.

The annealing scales the weights to integers below 2⁴⁴, so no sum over the 100,000 edges allowed reaches 2⁶¹. The temperatures use only operations that round alike on every machine. The same request therefore gives the same answer on all of them. Weights more than 2⁴⁴ times smaller than the largest count as zero here, but the final comparison uses the weights as given.

## Storage

The kernel holds a fixed three-word edge array (24 bytes), one byte of sufficient sets and scalar masks, counters and output. It allocates no heap storage. The graph, packed candidate matrix, neighbor lists, one word of pending lanes per vertex and compiler spill slots are separate.

The elimination step allocates nothing either. The caller's tables take 16 bytes per entry, at most 128 MiB, plus one bit per entry for the sides.

The annealing steps allocate nothing. The caller keeps 16 bytes for each neighbor and 22 for each vertex, at most 3.3 MB, and a second copy of the neighbors while it builds the list.

## Evidence

The [harness](../../verification/contracts/maxcut.rs) proves the predicate with Kani for every remaining count, edge mask, W and lane on the verification target. The unwind limit is nine including the scalar oracle. The executable test covers all 256 bytes, counts 0 through 65 and all eight edge patterns across the batch.

For the elimination step, Kani covers a vertex with two remaining neighbors and one table that depends on both, either or neither of them, for all 8-bit weights, entries and gains. The executable test compares up to seven neighbors and three tables with the definition.

For the annealing steps, Kani covers a ring of four vertices for all weights from −8 to 7 and all sides. It checks that moving any vertex keeps the guarantees above, and that a set of changed vertices moves back completely, alone and with the right gain. The loop over the sets is outside the proof. The executable test compares merging on ten vertices with the best of all choices that change whole sets.

Run `faqe benchmark maxcut` for the [40 archived graphs](../methods.md). The benchmark scores raw samples. `faqe solve` refines every sample with the flip kernel unless the request sets `refine` to false. It keeps the raw answer unless refinement finds a larger cut. A [Rust test](../../src/faqe/native/baseline.rs) compares packed refinement with a search of one candidate at a time. The [release audit](../standalone.md) compares refined answers with the 0.2.4 engine. These Kani proofs cover the kernel functions. They exclude floating-point rule construction, search convergence, sampling quality and the code that calls the elimination and annealing steps.

Annealing cannot tell whether its cut is a largest one. In the [Rust tests](../../rust/optimization/anneal.rs) it reaches the proven maximum of 90 random graphs with up to 119 vertices. On three [published graphs](https://arxiv.org/abs/2406.01743) with 120 and 156 vertices, which are out of reach for a proof, `faqe solve` finds the best cuts reported from IBM hardware. On 24 December 2026 we also compared it with a tabu search that had about 20 times the processor time, on 12 random graphs with three edges per vertex at each size. FAQE never had the smaller cut at 128 and 256 vertices. At 512 it was one edge short in 2 of 36 runs.

The `proof` in an answer is separate from Kani and does not depend on it. Weights are binary floating-point numbers, so each is an integer times a power of two and every sum is exact. FAQE keeps the sampled answer if it is already a largest cut and otherwise returns the one found by elimination. The [checker](../../verification/proof.py) repeats the elimination in the given order with Python integers and shares no code with FAQE. It fails if any cut weighs more than the answer. [Its tests](../../tests/test_proof.py) try every cut of small graphs. A [Rust test](../../tests/standalone.rs) compares FAQE's answers with every cut of graphs up to 12 vertices. The benchmark proves all 40 published maxima on every run.
