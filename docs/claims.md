# FAQE published claims

What FAQE says about 70 results from quantum hardware.

[README](../README.md) · [Documentation](README.md) · [Guide](guide.md) · [Reference](reference.md)

24 December 2026 · FAQE 0.3.6 · Claims from [QOBLIB](https://github.com/ZIB-AOPT/QOBLIB/tree/55384509a610f040bea517a6c16079ce5c4edf0d/07-independentset), the Quantum Optimization Benchmarking Library

## Result

QOBLIB collects answers to fixed problems from anyone who submits them. For independent sets, 70 of its results come from quantum hardware and state a size. FAQE [judged](guide.md#judge-a-claim) every one.

- **56 are best possible.** No independent set in the graph is larger.
- **14 are beaten.** The claimed set is independent, but FAQE found a larger one.

On 24 of the 28 graphs at least one claim is best possible.

| Graph | Vertices | Edges | Largest set | Claimed sizes |
|---|---:|---:|---:|---|
| aves-sparrow-social | 52 | 454 | 13 | 13, 13 |
| brock200-2 | 200 | 10,024 | 12 | 9 |
| c-fat200-1 | 200 | 1,534 | 18 | 18, 17 |
| C125-9 | 125 | 787 | 34 | 34, 34, 34, 32 |
| chesapeake | 39 | 170 | 17 | 17, 17 |
| es60fst01 | 123 | 159 | 60 | 60, 60, 60, 60 |
| es60fst02 | 186 | 280 | 88 | 88, 88, 88, 86, 86, 80 |
| es60fst03 | 113 | 142 | 55 | 55, 55, 55, 55 |
| es60fst04 | 162 | 238 | 78 | 78, 78, 78, 76, 73 |
| farm | 17 | 39 | 10 | 10, 10, 10 |
| football | 35 | 118 | 16 | 16, 16 |
| gen200_p0-9_44 | 200 | 1,990 | 44 | 44 |
| hamming6-2 | 64 | 1,824 | 2 | 2 |
| hamming6-4 | 64 | 704 | 12 | 12 |
| ibm32 | 32 | 90 | 13 | 13, 13 |
| insecta-ant-colony1-day38 | 56 | 1,134 | 6 | 6, 6, 6 |
| insecta-ant-colony3-day09 | 160 | 8,883 | 9 | 8 |
| johnson16-2-4 | 120 | 5,460 | 15 | 15, 15 |
| johnson8-2-4 | 28 | 210 | 7 | 3 |
| johnson8-4-4 | 70 | 1,855 | 5 | 5 |
| karate | 34 | 78 | 20 | 20, 20 |
| keller4 | 171 | 5,100 | 11 | 8 |
| mammalia-kangaroo-interactions | 17 | 91 | 4 | 4, 4 |
| MANN-a9 | 45 | 918 | 3 | 3, 3 |
| sloane_1dc_128 | 128 | 1,471 | 16 | 16, 16, 15, 14 |
| sloane_1dc_64 | 64 | 543 | 10 | 10, 10, 10 |
| sloane_1zc_128 | 128 | 1,120 | 18 | 18, 18, 18, 18, 16 |
| sloane_2dc_128 | 128 | 5,173 | 5 | 5, 5, 5 |

A claim is best possible when its size equals the largest set.

## Check it yourself

Build FAQE with `cargo build --release --locked`, then run the [script](../verification/claims.py) from the repository root.

```sh
python verification/claims.py
```

It prints this table in under a minute. The [checker](../verification/proof.py) confirms every verdict from the graph, the claim and FAQE's proof, and runs no FAQE code. The [claims](../verification/claims.json) come with the path of each source file. The first run downloads the graphs, 430 KB in total, and compares each with a pinned SHA-256.

## What a verdict leaves out

- **How the answer was found.** Speed, cost and the share of classical work are not judged. Most submissions name a classical computer next to the quantum one.
- **New optima.** QOBLIB already lists an optimal solution for each of these graphs. FAQE adds a proof that anyone can repeat.
- **One more result.** A submission for `es60fst01` states no size, and its author notes that the set contains 11 edges. It is not counted.
- **Other problems.** QOBLIB has nine more problem classes, which FAQE does not solve.
