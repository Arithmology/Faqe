# Pooled OR phase sampling

## Inputs

The [kernel](../../src/faqe/native/kernels/group_testing.rs) accepts complete Boolean tables of length 2ⁿ for 1 ≤ n ≤ 12. The empty pool must be negative. A draw takes the current active mask and a uniform binary64 variate in [0,1).

## Guarantees

Reject any table differing from f(x) = [x AND mask ≠ 0]. With k active items, each nonempty subset has probability 4/4ᵏ, and zero receives the remaining mass. At k = 0 only zero occurs. The caller returns discovered items and a separate completion flag.

## Invariant

At every doubling the high half either duplicates the verified prefix or is entirely positive. The draw deposits ordinal bits into active positions from low to high, preserving subset order and the inverse CDF boundary convention.

## Termination

At most 12 prefix doublings. Every deposit clears a set bit of the mask and shifts the rank. The caller consumes one phase query per step and stops at completion or the requested budget.

## Storage

At most 4,096 bytes of caller-owned table input. Mask verification borrows slices and draws use only scalars. The random generator and returned items live outside the kernel.

## Evidence

The [harness](../../verification/contracts/group_testing.rs) proves exact recognition on all eight-byte tables. Its independent sign sums check the inverse CDF at the start of every positive bin for all 64 six-item masks. Python tests check both sides of each boundary. Run `faqe benchmark group_testing` for published special cases and the 3,952 seeded controls.

The [checker](../../verification/proof.py) tests the returned items against the complete table. It rejects an answer that is not complete, because the answer reports only what the queries found.
