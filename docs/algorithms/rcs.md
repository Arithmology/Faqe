# Random circuit sampling on the archived H2 topologies

## Inputs

The numerical archive sampler uses a deck of 1 to 2³² words and a fixed prefix budget B no greater than the deck size. The caller validates positions in the unconsumed suffix. The [kernel](../../src/faqe/native/kernels/rcs.rs) rejects exhausted storage or a backward swap.

## Guarantees

Each position choice emits the same word as a dense Fisher–Yates swap with the current front. The tail enumerates the remaining permutation in order. A word is scored at most once per draw call. Repeated sampled outputs are still allowed by the separate replacement rule.

## Invariant

The sorted entries map outstanding positions to displaced words. Missing positions map to themselves. Removing front and chosen entries and inserting the former front at the chosen position adds at most one entry per step. The cursor consumes entries in ascending order during the tail.

## Termination

At most B swaps precede the suffix. Each binary search halves its interval. Each shift moves at most B entries. Each suffix step consumes one of the remaining words.

## Storage

The numerical sampler owns one fixed array of B packed u64 entries (8B bytes). The kernel borrows that array and uses scalar state. The sampler also accounts for output arrays, flags and RNGs. The separate tensor schedules retain their existing budgets.

## Evidence

[Proof and oracle](../../verification/contracts/rcs.rs) compare with a dense shuffle for all choices and prefix lengths on four words in Kani and seven words in executable tests. The release comparison checks all score requests, ordered draws and selected scores on 60 archived circuits at 12–32 qubits. Run `faqe benchmark rcs` for the [score replay](../STANDALONE.md). This contract covers the numerical sampler's permutation, excluding contractions and the separate exact circuit compiler.
