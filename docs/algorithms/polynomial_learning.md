# Boolean polynomial learning

## Inputs

A complete Boolean truth table with 2ⁿ entries, n from 1 through 12. The public degree bound is 1 through 4. The [kernel](../../src/faqe/native/kernels/polynomial_learning.rs) rejects unsupported lengths. The Rust solver rejects coefficients exceeding the degree promise.

## Guarantees

The coefficient for S equals the XOR of f(T) for every subset T of S. Return all nonzero coefficient indices in ascending order, including zero for a constant term. The reported phase-query budget describes the simulated circuit.

## Invariant

After j butterflies, each position contains the XOR over submasks of its j low bits with the other bits fixed. Combining disjoint halves extends that statement by one bit.

## Termination

Stride doubles to the table length in n passes. Each pass makes exactly 2ⁿ⁻¹ updates.

## Storage

One caller-owned byte per row, at most 4,096 bytes. The kernel transforms it in place with scalar scratch. The input and returned list of terms remain separate.

## Evidence

The [harness](../../verification/contracts/polynomial_learning.rs) proves the subset identity for every eight-byte input. The oracle enumerates all 256 three-variable functions and checks the maximum table size. Run `faqe benchmark polynomial_learning` for the 1,024 linear tables and 96 nonlinear controls. Published hardware evidence covers a special case.

The [checker](../../verification/proof.py) evaluates the returned polynomial at every input and compares it with the table. Every table has exactly one polynomial, so a match settles the answer.
