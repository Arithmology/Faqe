# Random circuit sampling on the archived H2 topologies

## Inputs

Use one of the ten H2 gate programs at each of 12, 16, 20, 24, 28 and 32 qubits. The [archive loader](../../rust/circuits/archive.rs) verifies the source digest and uses rebased QASM at 12 and compiled QASM at the other widths. The accepted instructions are U1q, rz, ZZ, RZZ and measurement. The instructions determine all gate entries and the classical output order. Hardware cross-entropy uses a separate set of measured bitstrings and published probabilities.

The numerical sampler uses a deck of 2 to 2³² words and a fixed prefix budget B no greater than the deck size. The caller validates positions in the unconsumed suffix. The [permutation kernel](../../src/faqe/native/kernels/rcs.rs) rejects exhausted storage or a backward swap.

## Guarantees

For a requested word x, contract the gate network with that output fixed and return 2ⁿ |⟨x|U|0⟩|². The sampler uses weights capped at eight. The reported linear XEB is the mean uncapped weight of the selected words minus one. Arithmetic is numerical. Through 20 qubits it uses complex double precision. Wider maps use complex single precision with double-precision preparation and final summation. The CPU and Metal paths share the same maps.

Each position choice emits the same word as a dense Fisher–Yates swap with the current front. The tail enumerates the remaining permutation in order. A word is scored at most once per draw call. Repeated sampled outputs are allowed by the separate replacement rule.

## Invariant

[Plans](../../rust/circuits/archive/plans.json) store only tree joins, boundary order and bond indices. Number the input tensors by wire, then the two tensors per parity gate in program order, then the measurement tensors by wire. Each join appends one tensor and removes its shared axes by summation. Cache keys project the output word onto the measured bits below that node. A parent with the same mask subsumes its child. A unitary basis change on a bond is cancelled by the conjugate transformation on its neighbor. The receiving mask includes the transferred dependencies.

The [in-place maps](../../rust/circuits/archive/maps.rs) use disjoint assignments of the untouched indices. Each row reads every input before writing. At 32 qubits, sum all four assignments to the two cut edges. The smaller trees preserve the reference reduction order at 12 and 16 qubits because even the low bits affect replacement sampling.

The sorted permutation entries map outstanding positions to displaced words. Missing positions map to themselves. Removing front and chosen entries and inserting the former front at the chosen position adds at most one entry per step. The cursor consumes entries in ascending order during the tail.

## Termination

At most B swaps precede the suffix. Each binary search halves its interval. Each shift moves at most B entries. Each suffix step consumes one of the remaining words. A contraction follows a finite acyclic plan, with each map evaluated once per required slice. The schedules are specific to the six pinned topologies. General circuit simulation can still require exponential work.

## Storage

The numerical sampler owns one array of B packed u64 entries (8B bytes), output slots, flags and RNGs. The kernel borrows that array and uses scalar state. The compiler checks a 64 MiB limit on cached tensor payloads and a separate 2²³ complex-float limit (64 MiB) on active map state. These are per-circuit bounds. Input parsing, hash tables, temporary buffers, executable and device resources also contribute to memory use. Each benchmark releases its circuit before constructing the next.

## Evidence

[Proof and oracle](../../verification/contracts/rcs.rs) compare with a dense shuffle for all choices and prefix lengths on four words in Kani and seven words in executable tests. The proof covers the permutation. Rust tests check entanglement, cache reuse, basis changes and input rejection. The [release comparison](../STANDALONE.md#fresh-h2-contraction) checks each fresh request, all 6,000 ordered draws, and independent published weights. The numerical contractions and the separate custom circuit solver are outside the permutation proof.
