# FAQE published claims

What FAQE says about 152 results from quantum hardware.

[README](../README.md) · [Documentation](README.md) · [Guide](guide.md) · [Reference](reference.md)

24 December 2026 · FAQE 0.3.7 · Results from [QOBLIB](https://github.com/ZIB-AOPT/QOBLIB/tree/55384509a610f040bea517a6c16079ce5c4edf0d/07-independentset), the Quantum Optimization Benchmarking Library, and from a [study](https://arxiv.org/abs/2511.22967) of two neutral-atom machines

## Result

All 152 results are independent sets, which means that no edge joins two of the chosen vertices. FAQE [judged](guide.md#judge-a-claim) every one.

- **120 are best possible.** No independent set in the graph is larger.
- **32 are beaten.** The claimed set is independent, but FAQE found a larger one.

| From | Results | Best possible | Beaten |
|---|---:|---:|---:|
| Accepted | 70 | 56 | 14 |
| Open | 53 | 41 | 12 |
| QuEra Aquila | 14 | 12 | 2 |
| Pasqal Fresnel | 15 | 11 | 4 |
| All | 152 | 120 | 32 |

The first two rows are submissions to QOBLIB. An open one was still waiting to be accepted on 24 December 2026. The next two rows are the neutral-atom machines.

## QOBLIB

QOBLIB collects answers to fixed problems from anyone who submits them. The last two columns give the size of every independent set that a submission credits to quantum hardware. FAQE takes the submitter's word for the hardware.

| Graph | Vertices | Edges | Largest set | Accepted | Open |
| --- | ---: | ---: | ---: | --- | --- |
| aves-sparrow-social | 52 | 454 | 13 | 13, 13 | 13 |
| brock200-2 | 200 | 10,024 | 12 | 9 | 10 |
| brock400-1 | 400 | 20,077 | at least 25 | – | 23 |
| c-fat200-1 | 200 | 1,534 | 18 | 18, 17 | 18, 18 |
| C125-9 | 125 | 787 | 34 | 34, 34, 34, 32 | 34, 34, 28 |
| C500-9 | 500 | 12,418 | at least 57 | – | 50 |
| chesapeake | 39 | 170 | 17 | 17, 17 | 17, 17, 16 |
| es60fst01 | 123 | 159 | 60 | 60, 60, 60, 60 | 60, 56 |
| es60fst02 | 186 | 280 | 88 | 88, 88, 88, 86, 86, 80 | 88 |
| es60fst03 | 113 | 142 | 55 | 55, 55, 55, 55 | 55 |
| es60fst04 | 162 | 238 | 78 | 78, 78, 78, 76, 73 | 78 |
| farm | 17 | 39 | 10 | 10, 10, 10 | 10, 10, 10 |
| football | 35 | 118 | 16 | 16, 16 | 16 |
| gen200_p0-9_44 | 200 | 1,990 | 44 | 44 | – |
| hamming6-2 | 64 | 1,824 | 2 | 2 | 2 |
| hamming6-4 | 64 | 704 | 12 | 12 | 12, 12 |
| ibm32 | 32 | 90 | 13 | 13, 13 | 13, 13 |
| insecta-ant-colony1-day38 | 56 | 1,134 | 6 | 6, 6, 6 | 6, 5 |
| insecta-ant-colony3-day09 | 160 | 8,883 | 9 | 8 | 9 |
| johnson16-2-4 | 120 | 5,460 | 15 | 15, 15 | 15, 15 |
| johnson8-2-4 | 28 | 210 | 7 | 3 | 7, 7 |
| johnson8-4-4 | 70 | 1,855 | 5 | 5 | 5, 5 |
| karate | 34 | 78 | 20 | 20, 20 | 20, 20, 20, 20 |
| keller4 | 171 | 5,100 | 11 | 8 | 11 |
| mammalia-kangaroo-interactions | 17 | 91 | 4 | 4, 4 | 4 |
| MANN-a9 | 45 | 918 | 3 | 3, 3 | 3, 3 |
| R_1000_005_1 | 1,000 | 24,670 | at least 115 | – | 100 |
| R_500_005_1 | 500 | 6,256 | at least 90 | – | 82 |
| sloane_1dc_128 | 128 | 1,471 | 16 | 16, 16, 15, 14 | 16, 12 |
| sloane_1dc_64 | 64 | 543 | 10 | 10, 10, 10 | 10, 8 |
| sloane_1zc_128 | 128 | 1,120 | 18 | 18, 18, 18, 18, 16 | 18, 18, 17 |
| sloane_2dc_128 | 128 | 5,173 | 5 | 5, 5, 5 | 5 |

A claim is best possible when its size equals the largest set. On 27 of the 32 graphs at least one claim is.

On the four graphs marked "at least", FAQE has no proof. It found a larger set than the claimed one, but an even larger one may exist, and QOBLIB lists one for three of them.

## Neutral atoms

The study placed atoms on a square grid and joined all neighbors by an edge, also the diagonal ones. QuEra's Aquila and Pasqal's Fresnel then measured which atoms to choose. The last two columns give the largest independent set among [all published samples](https://github.com/alejomonbar/Benchmarking-neutral-atom-QPUs/tree/5a2d68444d0dd21e9394209e436a58cf718fb8fb) of each machine.

| Vertices | Edges | Largest set | Pasqal Fresnel | QuEra Aquila |
| ---: | ---: | ---: | --- | --- |
| 11 | 17 | 4 | 4 | 4 |
| 13 | 27 | 4 | 4 | 4 |
| 17 | 31 | 6 | 6 | 6 |
| 21 | 50 | 7 | 7 | 7 |
| 25 | 47 | 9 | 9 | 9 |
| 30 | 69 | 9 | 9 | 9 |
| 34 | 74 | 14 | 14 | 14 |
| 41 | 110 | 15 | 15 | 15 |
| 44 | 86 | 16 | 16 | – |
| 54 | 141 | 16 | 16 | – |
| 56 | 135 | 21 | 21 | 21 |
| 68 | 194 | 22 | 21 | – |
| 70 | 163 | 24 | 23 | 24 |
| 84 | 196 | 29 | 26 | 29 |
| 85 | 242 | 25 | 24 | 25 |
| 100 | 235 | 34 | – | 32 |
| 102 | 300 | 31 | – | 29 |

Both machines reached the largest set on every graph they ran up to 56 vertices, and Aquila up to 85. The proofs confirm what the study reports.

## Check it yourself

Build FAQE with `cargo build --release --locked`, then run the [script](../verification/claims.py) from the repository root.

```sh
python verification/claims.py
```

It prints these tables in under a minute. The [checker](../verification/proof.py) confirms every verdict from the graph, the claim and FAQE's proof, and runs no FAQE code. The answers from [QOBLIB](../verification/claims.json) and from the [neutral-atom machines](../verification/neutral-atoms.json) come with the path of each source file. The first run downloads the graphs, 2 MB in total, and compares each with a pinned SHA-256.

## What a verdict leaves out

- **How the answer was found.** Speed, cost and the share of classical work are not judged. Most submissions to QOBLIB name a classical computer next to the quantum one.
- **New optima.** QOBLIB already lists an optimal solution for 29 of its 32 graphs. FAQE adds a proof that anyone can repeat for 28 of them.
- **One more result.** A submission for `es60fst01` states no size, and its author notes that the set contains 11 edges. It is not counted.
- **Other problems.** QOBLIB has nine more problem classes, which FAQE does not solve.
