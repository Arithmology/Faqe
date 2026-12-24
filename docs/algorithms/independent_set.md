# Independent set repair and exact elimination

## Inputs

[Repair](../../src/faqe/native/kernels/independent_set.rs) receives availability A and proposal P as two arrays of 18 unsigned 16-bit words. Bits 0 through 10 are rows. Higher bits and proposals outside A have no effect. Any two distinct sites at Chebyshev distance one conflict. The benchmark uses this kernel.

`faqe solve` takes any graph with up to 4,096 vertices. It fills a sampled proposal in the same two passes in vertex order, then applies the [elimination step](maxcut.md) of MaxCut.

## Guarantees

Visit A ∩ P first and A ∖ P second, in ascending (column, row) order within each pass. Accept a vertex exactly when it has no accepted neighbor. The result S is a subset of A, independent and **maximal**. Every vertex of A ∖ S touches S. A maximum cardinality guarantee would be false. On a full 3 × 3 board a proposed center gives one vertex while four corners fit.

`faqe solve` replaces the filled proposal if a larger set exists. Unless `proof` is null, no independent set is larger than the answer.

## Invariant

At each column boundary, blocked column c + 1 contains the closed neighborhoods of all earlier picks in column c or an adjacent column. Within a column, choosing the lowest available bit removes it and its vertical neighbors. Union distributes over the shifts, so one update per column suffices. Blocking only grows. Every rejected vertex remains covered.

For the elimination, every edge has weight 1 and every vertex has the gain 1 minus its degree. Put k chosen vertices on side one and let e edges join two of them. An edge with one chosen end takes 1 through the degree and gives it back as a crossing edge. An edge with two chosen ends takes 2. The total is therefore k − 2e. Dropping one end of such an edge raises the total by at least 1, so the best choices contain no edge. Their total is the size of the largest independent set.

## Termination

Two passes visit 18 columns each. The remaining mask strictly decreases on a pick and loses at least one of 11 bits. A site belongs to exactly one pass, so at most 198 picks occur. Empty masks require no picks.

The elimination has the [limits](maxcut.md#termination) of MaxCut. Beyond them `proof` is null. The answer is then the filled proposal, which is maximal but not always largest.

## Storage

The repair kernel uses 20 padded u16 words (40 bytes) of scratch, 18 u16 words (36 bytes) of output and scalar locals. It allocates no heap storage. This accounting excludes archive loading, graph construction, sampling, the separate optimum calculation and compiler spill slots. The elimination tables take at most 128 MiB.

## Evidence

The [harness](../../verification/contracts/independent_set.rs) proves subset, independence and exact greedy order with Kani for every pair of full board masks, including padding. Every rejected proposal must have a selected proposal earlier in the order. Every other rejection must have a previously selected neighbor. These witnesses also establish maximality. A second proof compares a column to a scalar scan. The unwind limits are 20 and 12 with unwinding assertions enabled. A coordinate oracle checks order on all 786,432 pairs of 3 × 3 masks at three placements and on full-size cases.

Run `faqe benchmark independent_set` for the [archived comparison](../methods.md). The Kani proofs cover repair and [one elimination step](maxcut.md#evidence). The proposal distribution, the general-graph solver and the exact optimum of the benchmark are outside their scope.

The `proof` in an answer is the elimination order. It does not depend on Kani. The [checker](../../verification/proof.py) takes 1 off for every edge inside a choice, repeats the elimination in that order and fails if any independent set is larger. [Its tests](../../tests/test_proof.py) try every set in small graphs. A [Rust test](../../tests/standalone.rs) compares FAQE's answers with every set in graphs up to 12 vertices. The [release audit](../standalone.md) checks the proofs of 900 archived arrays. A single run on 24 December 2026 over all 582,563 nonempty arrays gave a proof for each, and every answer had the size found by a separate search over columns.
