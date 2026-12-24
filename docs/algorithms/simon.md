# Simon measurement simulation

## Inputs

The caller validates a complete table with 2ⁿ labels, n from 1 through 12, and rejects malformed promises. The [kernel](../../src/faqe/native/kernels/simon.rs) receives the validated support mask s and a uniform rank below 2ⁿ for s = 0 or 2ⁿ⁻¹ otherwise.

## Guarantees

Return the rank-th n-bit word y in ascending order satisfying even parity of y AND s. Every allowed word has equal mass. The existing decoder receives only sampled equations and can return an undetermined result.

## Invariant

Lower bits below the least significant set position of s stay unchanged. Higher bits shift up once. The inserted bit makes parity even. Different higher prefixes remain ordered, and within a prefix the inserted bit is constant.

## Termination

A single word uses a fixed sequence of bit operations. The caller consumes one variate per shot, at most 4,096 through the API or 8,200 in the archive.

## Storage

The word kernel uses u32 scalars. Variates stream directly from PCG64. The validation set, generator, decoder and returned shots are separate.

## Evidence

The [harness](../../verification/contracts/simon.rs) proves range, parity, identity for s = 0 and strict rank order at width 12. It also enumerates every eight-bit support. Dense register tests check seeded order. Run `faqe benchmark simon` for 22 IonQ Aria records and the varied-table controls. The proof covers measurement expansion only.

The [checker](../../verification/proof.py) tests a returned period against the complete table. Two inputs must have equal labels exactly when they differ by the period. An undetermined result stays null, although the table would settle it, because the answer reports what the samples show.
