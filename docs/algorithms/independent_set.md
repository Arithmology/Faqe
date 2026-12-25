# Independent set repair, exact and weighted search

## Inputs

[Repair](../../src/faqe/native/kernels/independent_set.rs) receives availability A and proposal P as two arrays of 18 unsigned 16-bit words. Bits 0 through 10 are rows. Higher bits and proposals outside A have no effect. Any two distinct sites at Chebyshev distance one conflict. The benchmark uses this kernel.

`faqe solve` takes any graph with up to 4,096 vertices. It fills a sampled proposal in the same two passes in vertex order, then applies the [elimination step](maxcut.md) of MaxCut. If that is out of reach, it searches with the clique step instead. If that search takes too long as well, a weighted search looks for a larger set.

The clique step receives a set of vertices as bits in 64-bit words and the neighbors of each vertex in the same form. The caller guarantees rows of equal length.

The moves of the weighted search receive a set that may hold edges, with one byte per vertex. Every edge has a number and an integer weight, and every vertex lists its neighbors with the edges to them, each once. For every vertex the search keeps a score, and it keeps a list of edges with room for all of them. The caller guarantees that no sum overflows.

## Guarantees

Visit A ∩ P first and A ∖ P second, in ascending (column, row) order within each pass. Accept a vertex exactly when it has no accepted neighbor. The result S is a subset of A, independent and **maximal**. Every vertex of A ∖ S touches S. A maximum cardinality guarantee would be false. On a full 3 × 3 board a proposed center gives one vertex while four corners fit.

The clique step takes the first vertex of its set, then every later one that is joined to all those taken before it. These vertices leave the set and nothing else changes. The step returns their number.

A move of the weighted search puts one vertex into the set or takes it out. Afterwards the score of every vertex is the total weight of its edges into the set, and the list holds every edge with both ends in the set, once. Each neighbor of the vertex that moved learns its new score and whether it is in the set. Making the edges heavier adds one to the weight of every edge in the set and keeps the scores right.

`faqe solve` replaces the filled proposal by any larger set it finds. The weighted search hands back only a set without an edge. No vertex can join the answer. Unless `proof` is null, no independent set is larger.

## Invariant

At each column boundary, blocked column c + 1 contains the closed neighborhoods of all earlier picks in column c or an adjacent column. Within a column, choosing the lowest available bit removes it and its vertical neighbors. Union distributes over the shifts, so one update per column suffices. Blocking only grows. Every rejected vertex remains covered.

For the elimination, every edge has weight 1 and every vertex has the gain 1 minus its degree. Put k chosen vertices on side one and let e edges join two of them. An edge with one chosen end takes 1 through the degree and gives it back as a crossing edge. An edge with two chosen ends takes 2. The total is therefore k − 2e. Dropping one end of such an edge raises the total by at least 1, so the best choices contain no edge. Their total is the size of the largest independent set.

For the search, an independent set has at most one vertex in each clique. Say the answer has k vertices more than the search has picked. Take k cliques out of the vertices that are still free. A larger set then needs one of the vertices left over. The search picks each of these in turn, which rules out its neighbors and leaves k − 1, and then drops it for good. If none is left over, this branch holds nothing larger. So the search finds a larger set if there is one, for every order of the vertices. The order only sets the cost.

The weighted search follows [NuMVC](https://arxiv.org/abs/1402.0584) by Cai, Su, Luo and Sattar, a search for small vertex covers, whose complements are the independent sets. It holds a set that may contain edges, and at each step the vertex outside with the lowest score joins. If the set held no edge before the step, it was independent, and the search keeps it if it is the largest so far. Otherwise the step is an exchange. The vertex that left last may not join, and afterwards one end of a random edge in the set leaves. It is an end with a neighbor that moved since the end joined, if there is one, then the end with the higher score. Then every edge in the set becomes one heavier, so edges that stay in the set grow harder to keep, and the search moves on to other parts of the graph. Among vertices with equal scores, the one that moved longest ago goes first. NuMVC also lightens all weights from time to time, which this search leaves out.

## Termination

Two passes visit 18 columns each. The remaining mask strictly decreases on a pick and loses at least one of 11 bits. A site belongs to exactly one pass, so at most 198 picks occur. Empty masks require no picks.

The elimination has the [limits](maxcut.md#termination) of MaxCut. Beyond them the [caller](../../rust/optimization/cliques.rs) turns to the search. It first makes 2¹⁶ moves to enlarge the proposal. Each move picks the vertex with the fewest picked neighbors and drops those neighbors, which can return ten moves later at the earliest. Vertices with many neighbors come last in the order, and the search picks from the end.

The clique step clears a bit for every vertex it takes. Each branch of the search picks or drops a vertex. The search stops once it has read 2²⁷ words of neighbor rows, counting at least four per row. `proof` is then null, and a larger set may exist.

A move of the weighted search updates each neighbor once, and making the edges heavier visits each edge of the set once. The search reads every vertex at each step and stops after 2²⁹ units of work, one for each vertex read or neighbor updated, or after 2²⁴ steps. A weight grows by one at most once a step, and every step reads all vertices, so no score reaches 2³⁰ and a score fits into one 64-bit key with the step of the vertex's last move. The search uses only integers and a seeded random number generator, so the same request gives the same answer on every machine.

## Storage

The repair kernel uses 20 padded u16 words (40 bytes) of scratch, 18 u16 words (36 bytes) of output and scalar locals. It allocates no heap storage. This accounting excludes archive loading, graph construction, sampling, the separate optimum calculation and compiler spill slots. The elimination tables take at most 128 MiB. The clique step allocates nothing and works in one row that the caller provides. The neighbor rows of the search take one bit per pair of vertices, at most 2 MiB, and each vertex it has picked adds three rows of one bit per vertex. The moves of the weighted search allocate nothing. The search keeps 51 bytes for each vertex and 40 for each edge, at most 4.3 MB.

## Evidence

The [harness](../../verification/contracts/independent_set.rs) proves subset, independence and exact greedy order with Kani for every pair of full board masks, including padding. Every rejected proposal must have a selected proposal earlier in the order. Every other rejection must have a previously selected neighbor. These witnesses also establish maximality. A second proof compares a column to a scalar scan. A third proof covers the clique step for five vertices on both sides of a word boundary, with any set and any rows. Exactly the vertices described above leave. A fourth covers one move of the weighted search on every graph with four vertices. It starts from any set, any weights below 2³² and a list that holds the edges in the set once, in any order. After the move the scores and the list are again as described, every neighbor of a vertex that moves learns of it once, and making the edges heavier changes exactly the weights of the edges in the set. The search starts from a set without edges and an empty list, and its weights stay below 2³², so this holds after any number of moves. The unwind limits are 20, 12, 7 and 7 with unwinding assertions enabled. Executable tests repeat the third proof for all graphs on five vertices at three placements, and the fourth for every graph, set and order on four vertices with three sets of weights and for every four moves from the empty set. A coordinate oracle checks order on all 786,432 pairs of 3 × 3 masks at three placements and on full-size cases.

Run `faqe benchmark independent_set` for the [archived comparison](../methods.md). The Kani proofs cover repair, the clique step, [one elimination step](maxcut.md#evidence) and the moves of the weighted search. The proposal distribution, the general-graph solver and the exact optimum of the benchmark are outside their scope.

The `proof` in an answer is an elimination order or a search order. It does not depend on Kani. For an elimination order, the [checker](../../verification/proof.py) takes 1 off for every edge inside a choice and repeats the elimination. For a search order it repeats the search. It fails if any independent set is larger. [Its tests](../../tests/test_proof.py) try every set in small graphs. A [Rust test](../../tests/standalone.rs) compares FAQE's answers with every set in graphs up to 12 vertices, and with a plain search in dense graphs up to 64. FAQE and the checker also agree on the largest sets of 28 [published graphs](../claims.md). The [release audit](../standalone.md) checks the proofs of 900 archived arrays. A single run on 24 December 2026 over all 582,563 nonempty arrays gave a proof for each, and every answer had the size found by a separate search over columns.

The weighted search cannot tell whether its set is a largest one. In the [Rust tests](../../rust/optimization/conflicts.rs) it starts from a single vertex with 1/128 of its work and reaches the proven largest set of 80 random graphs with 40 to 119 vertices. It keeps the set it was given unless it finds a larger one, and the same seed gives the same set on every machine. On R_1000_005_1 from [QOBLIB](../claims.md), which is out of reach for a proof, `faqe judge` finds 115 vertices where 0.3.7 found 109.
