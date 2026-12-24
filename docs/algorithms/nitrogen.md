# Nitrogen configuration selection

## Inputs

Sixteen orbitals with five occupied orbitals per spin. The caller supplies 16 orbital energies and the 11 × 5 × 11 × 5 virtual/occupied integral block in binary64. The [kernel](../../src/faqe/native/kernels/nitrogen.rs) validates dimensions and a limit of 1–606 strings. The archived calculation uses 160. Fresh calculations use 208.

## Guarantees

Take the reference, the 55 singles and then the highest-ranked doubles up to the limit. A double i,j → a,b has score

    |(ai|bj) − (bi|aj)| / (0.01 + |εᵢ + εⱼ − εₐ − εᵦ|).

Larger determinant labels win exact ties. The result is sorted by label and has five occupied orbitals per string. A sparse Davidson solver checks the selected-space residual against 2 × 10⁻⁸. See the [standalone audit](../STANDALONE.md) for orbital conventions.

## Invariant

Strictly ordered pairs remove two distinct occupied bits and add two distinct virtual bits. This enumerates each double once and separates doubles from the reference and singles.

## Termination

There are exactly 10 occupied pairs and 55 virtual pairs, yielding 550 scores. The two in-place sorts operate on at most 550 and 606 entries respectively. The native eigensolver stops after at most 180 iterations, with 22 vectors per restart. Fresh RHF stops after at most 96 iterations.

## Storage

550 binary64/u16 records (8,800 bytes on the tested targets) and in-place sort stack. Caller-owned input is 128 bytes of energies plus 24,200 bytes of integrals. Output is two bytes per determinant. Integral restoration, orbitals and the eigensolver are outside the kernel.

## Evidence

[Proof and oracle](../../verification/contracts/nitrogen.rs) prove particle conservation and domain rejection for all excitation indices. An independent enumeration checks tie order. The paired release audit compares energies on 24 archived bond lengths. Run `faqe benchmark nitrogen` for the energy comparison. Kani excludes integral generation, orbital optimization, ranking accuracy and the eigensolver.

The [checker](../../verification/proof.py) does not cover this task. The energy is an upper bound from a chosen set of configurations. Confirming it would take the integrals and the whole wavefunction, which the answer does not contain.
