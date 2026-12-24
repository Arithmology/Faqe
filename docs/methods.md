# FAQE methods

How each comparison is computed.

[README](../README.md) · [Documentation](README.md) · [Guide](guide.md) · [Reference](reference.md)

## Optimization and physics

The sampler orders graph edges by absolute weight, shuffles ties once per block of 64 candidates, and builds a spanning forest. Each chord supplies a gain or loss for flipping a parity along its tree path. These totals select the child error probability from 0, 1/64, 1/16 and 1/4. The Python and Rust implementations share the same deterministic stream. The rule was developed on the cubic and 144-node heavy-hex groups. The held-out 105-node group shares some weights with the 144-node graphs.

The MaxCut benchmark scores raw samples as (cut − minimum) / (maximum − minimum), before any local search. Outside the benchmark, `faqe solve` also flips single vertices in every sample while that enlarges the cut, then finds and [proves](algorithms/maxcut.md) the largest cut by vertex elimination when the graph is within reach. If it is not, simulated annealing looks for a larger cut. The benchmark proves all 40 published maxima by elimination. Independent set takes one side of the cut and fills nonconflicting vertices in index order. Each archive array defines one king graph. A loaded site missing at readout is selected. Both local and hardware proposals undergo the same repair. Knapsack edge weights are dot products of normalized resource demands. We prioritize proposed items in value-per-resource order and fill spare capacity. Hardware and local scoring use the same repair. For both tasks `faqe solve` goes on to find and prove a [largest set](algorithms/independent_set.md) or a [best packing](algorithms/knapsack.md) when the problem is within reach. The benchmarks score the repaired samples, and the knapsack benchmark proves all 12 published optima. Five separate local batch maxima are averaged per graph or instance. IBM contributes one selected batch.

The spin solver evolves a Majorana covariance matrix in the even sector of a periodic transverse-field Ising model with field 0.2. The analytic check is a momentum sum. This shortcut depends on the specified Hamiltonian. For nitrogen, each spin space contains the reference determinant, all single excitations and the strongest same-spin double excitations up to 160 strings. PySCF diagonalizes their product space. An offline example generates fresh RHF orbitals. Use the archive benchmark when comparing to IBM, since orbital conventions can change the selection.

## Circuit API

```python
from faqe import Circuit, Wire, Parity, compile_exact

gates = (Wire(0, 1, 1), Wire(1, 1, 1j), Parity(0, 1, 1+1j))
c = Circuit(2, gates, (0, 1), len(gates))
plan = compile_exact(c, cells=65536)
words, stats = plan.draw(seed=1, k=100)
```

The register starts in zero. Wire(q,a,b) represents rows (a,−conj(b)) and (b,conj(a)). A parity gate multiplies even states by d and odd states by conj(d). Overall scaling cancels. Gates must be nonzero. The measurement tuple maps each wire to its output bit. For JSON custom gates use [real, imaginary] numbers, for example `{"task":"rcs","n":1,"gates":[{"q":0,"a":[1,0],"b":[1,0]}]}`.

The exact sampler clears the binary denominators of the supplied finite gate entries. It samples independently with replacement with weights min(2ⁿ P(x), 8), normalized across output words. Rounding already incurred when evaluating trigonometric functions is outside this guarantee. Capping changes the ideal distribution. A request may return repeated words while evaluating each requested word at most once in a draw call.

## Where the exponential work disappears

For quadratic phases, write the hidden sum as Σᵤ i^q(u) (−1)^(uᵀBy). In its squared modulus, pair a path with the path displaced by d. Summing over u gives zero unless Md = 0, where M is the binary polar matrix of q. The remaining character sum is nonzero only if dᵀBy = q(d)/2 modulo two for every kernel generator. The surviving multiplier is 2^(h + nullity), with h hidden bits. Binary elimination finds the support directly. One exceptional hidden bit can still be handled by translating between the two quadratic sums or separating their affine supports. This extends [established quadratic-form simulation techniques](https://arxiv.org/abs/2109.08629).

For repeated pairs and cycles the solver counts assignments with a shared local pattern. It sums capped binomial multiplicities one row at a time, retaining weighted choices and drawing concrete words at the end. Intermediate choices can be replaced. The maximum row storage grows linearly in the number of repeated units. Integer bit lengths and circuit descriptions also contribute to memory.

Other cases use bounded variable elimination followed by a Gray-code walk. With h residual hidden bits and r active output bits the worst case is 2^h paths per score and up to 2^r scores. The cell limit controls memo entries, not total process bytes. The JSON interface rejects more than 20 residual hidden bits. The direct Python compiler exposes the unrestricted plan. There is no general polynomial-time guarantee.

In [512 small tests](exact.json), 325 circuits avoided enumerating hidden paths and 187 used the general plan. The exact [synthetic scaling runs](scale.json) include 512-qubit examples. These examples have special structure. The 60 H2 results use separate numerical tensor schedules, with double precision through 20 qubits and single-precision contractions above that. These schedules apply to the pinned topologies. They never assume that the synthetic shortcuts apply to the H2 circuits.

## Audit

The numerical sampler retains one score per output slot. The shuffle tracks only a bounded prefix. No growing score history is required. The 24- and 28-qubit schedules move two-level basis changes to a central bond, allowing local pieces to be retained by their measurement dependencies. Earlier measurements counted 4,204,510 repeated internal builds at these two widths. The revised run observed no repeated scheduled keys. This statement concerns those scheduled nodes and those inputs.

The standalone batch operator in faqe.batch consumes a writable array, sorts keys in place, evaluates each distinct key once, and restores the original order. It retains no state across batches. The two 10,000-stream routing tests exercise that operator separately from circuit evaluation. Milfoil checks integer side conditions in verification/bounds.json, including row size and rank-nullity arithmetic. These checks do not prove the circuit implementation.
