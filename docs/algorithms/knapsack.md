# Multiple-constraint knapsack repair

## Inputs

Binary proposals, 1–512 items, 1–512 resources, nonnegative integer costs and positive capacities up to 10¹². The caller supplies items in stable descending density order. The [kernel](../../src/faqe/native/kernels/knapsack.rs) rejects inconsistent dimensions, a non-permutation or a nonbinary proposal.

## Guarantees

Visit proposed items first and the complement second. Accept an item exactly when all its costs fit. The resulting proposal is feasible and maximal under additions. Its value need not be optimal. The existing scorer chooses the earliest highest value.

## Invariant

Each remaining capacity equals the initial amount minus the costs of accepted items. Test every resource before subtracting any cost. A rejection changes no balance. Nonnegative costs ensure a rejected item cannot become feasible later.

## Termination

For each candidate the two passes visit at most 1,024 positions. Each item is considered once and checks or updates at most 512 resources per scan.

## Storage

4,096 bytes of remaining capacities and 512 bytes of permutation flags, plus scalars. The caller owns the item-major cost matrix, capacities, order and one byte per item per proposal in each input and output batch.

## Evidence

[Proof and oracle](../../verification/contracts/knapsack.rs) prove atomic spending for every pair of u64 capacities and costs. Exhaustive small instances compare the result with a lexicographic search over every feasible set. Run `faqe benchmark knapsack` for all 12 archives. The proof excludes the proposal generator and floating-point density calculation.
