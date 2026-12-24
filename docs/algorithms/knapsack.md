# Multiple-constraint knapsack repair and exact search

## Inputs

Binary proposals, 1–512 items, 1–512 resources, nonnegative integer costs and positive capacities up to 10¹². The caller supplies items in stable descending density order. The [kernel](../../src/faqe/native/kernels/knapsack.rs) rejects inconsistent dimensions, a non-permutation or a nonbinary proposal.

The gain step takes the value of an item, one price per resource and the costs of the item. Prices are integers in units of 2⁻⁶⁰ and at least zero.

## Guarantees

Visit proposed items first and the complement second. Accept an item exactly when all its costs fit. The resulting proposal is feasible and maximal under additions. Its value need not be optimal. The existing scorer chooses the earliest highest value.

The gain step returns the value minus the price of everything the item uses. `faqe solve` uses it to search for a better packing. Unless `proof` is null, no packing is worth more than the answer.

## Invariant

Each remaining capacity equals the initial amount minus the costs of accepted items. Test every resource before subtracting any cost. A rejection changes no balance. Nonnegative costs ensure a rejected item cannot become feasible later.

A packing is worth the price of what it uses plus the gains of its items. No packing is therefore worth more than the price of all capacity plus every positive gain. This holds for any prices of zero or more. Good ones make the bound low.

The [search](../../rust/optimization/prices.rs) settles one item at a time, the largest gain or loss first. Taking an item with a negative gain or leaving one with a positive gain lowers the bound by that amount. A choice is dropped once its bound rules out a packing better than the best so far. Values and costs are integers and prices are multiples of 2⁻⁶⁰, so every comparison is exact.

## Termination

For each candidate the two passes visit at most 1,024 positions. Each item is considered once and checks or updates at most 512 resources per scan.

The prices follow the slope of the bound for at most 4,000 rounds, or fewer on large problems. The search goes no deeper than the number of items. It ends without a proof after reading 2²⁵ capacities, where every branch counts as at least eight. The answer is then the best packing found.

## Storage

4,096 bytes of remaining capacities and 512 bytes of permutation flags, plus scalars. The caller owns the item-major cost matrix, capacities, order and one byte per item per proposal in each input and output batch. The gain step holds only scalars. The search keeps the capacities left after every choice and the costs as shares of capacity, at most 2.1 MB each.

## Evidence

[Proof and oracle](../../verification/contracts/knapsack.rs) prove atomic spending for every pair of u64 capacities and costs. They also prove the bound for two items and two resources with all amounts and prices below eight. Exhaustive small instances compare the result with a lexicographic search over every feasible set. A second test checks the bound for every choice of five items, with amounts beyond the input limit. The Kani proofs exclude the proposal generator, the floating-point density calculation, the choice of prices and the search.

The `proof` in an answer is the list of prices. It does not depend on Kani. The [checker](../../verification/proof.py) repeats the search with these prices in Python integers and fails if a better packing exists. Poor prices only make it slower. [Its tests](../../tests/test_proof.py) try every packing of small problems. A [Rust test](../../tests/standalone.rs) compares FAQE's answers with every packing of up to ten items.

Run `faqe benchmark knapsack` for all 12 archives. It scores the repaired samples and proves every published optimum on each run. We also tried 20 random problems per size. All of them got a proof up to 150 items with one or two resources, up to 40 with five and up to 20 with ten. Problems whose values follow their costs are the hardest.
