"""One validated JSON contract shared by Python, the CLI and MCP."""

from collections import Counter
from copy import deepcopy
from typing import Annotated, Literal

import numpy as np
from pydantic import BaseModel, ConfigDict, Field, StrictFloat, StrictInt, TypeAdapter

from . import discovery
from .benchmarks import TASKS, Task
from .circuits import Circuit, Parity, Wire, compile_exact, complete, paired
from .circuits.histories import Plan
from .knapsack import knapsack
from .optimization import independent_set, maxcut
from .spin import simulation


class Input(BaseModel):
    model_config = ConfigDict(extra="forbid", allow_inf_nan=False)


Size = Annotated[StrictInt, Field(ge=1, le=4096)]
Index = Annotated[StrictInt, Field(ge=0)]
Seed = Annotated[StrictInt, Field(ge=0, le=2**64 - 1)]
Amount = Annotated[StrictInt, Field(ge=0, le=10**12)]
Number = Annotated[StrictFloat, Field(ge=-1e100, le=1e100)]
Pair = tuple[Number, Number]


class Cut(Input):
    task: Literal["maxcut"]
    n: Size
    edges: list[tuple[Index, Index, Number]] = Field(max_length=100000)
    shots: Size = 4096
    seed: Seed = 0


class Independent(Input):
    task: Literal["independent_set"]
    n: Size
    edges: list[tuple[Index, Index]] = Field(max_length=100000)
    seed: Seed = 0


class Pack(Input):
    task: Literal["knapsack"]
    values: list[Amount] = Field(min_length=1, max_length=512)
    weights: list[list[Amount]] = Field(min_length=1, max_length=512)
    capacity: list[Annotated[Amount, Field(gt=0)]]
    shots: Size = 1000
    seed: Seed = 0


class Spin(Input):
    task: Literal["spin"]
    n: Annotated[StrictInt, Field(ge=2, le=256)] = 32
    times: list[Annotated[StrictFloat, Field(ge=0, le=1e6)]] = Field(
        min_length=1, max_length=4096
    )


class Nitrogen(Input):
    task: Literal["nitrogen"]
    bond_angstrom: Annotated[StrictFloat, Field(ge=0.7, le=3.0)] = 1.1


class Transfer(Input):
    q: Index
    a: Pair
    b: Pair


class Interaction(Input):
    q: Index
    other: Index
    d: Pair


class Sampling(Input):
    task: Literal["rcs"]
    n: Annotated[StrictInt, Field(ge=1, le=512)]
    family: Literal["cycle", "pairs", "clique", "custom"] = "custom"
    gates: list[Transfer | Interaction] = Field(default_factory=list, max_length=5000)
    shots: Size = 100
    seed: Seed = 0
    cells: Annotated[StrictInt, Field(ge=0, le=65536)] = 65536


Bit = Annotated[StrictInt, Field(ge=0, le=1)]
BooleanTable = Annotated[list[Bit], Field(min_length=2, max_length=4096)]


class Backtracking(Input):
    task: Literal["backtracking"]
    n: Annotated[StrictInt, Field(ge=1, le=12)]
    clauses: list[Annotated[list[StrictInt], Field(max_length=24)]] = Field(
        max_length=1024
    )
    bits: Annotated[StrictInt, Field(ge=1, le=9)] = 6


class Polynomial(Input):
    task: Literal["polynomial_learning"]
    table: BooleanTable
    degree: Annotated[StrictInt, Field(ge=1, le=4)] = 2


class Simon(Input):
    task: Literal["simon"]
    table: list[Annotated[StrictInt, Field(ge=0, le=2**32 - 1)]] = Field(
        min_length=2, max_length=4096
    )
    shots: Size = 32
    seed: Seed = 0


class Amplitude(Input):
    task: Literal["amplitude_estimation"]
    amplitudes: list[Number] = Field(min_length=2, max_length=4096)
    good: list[Index] = Field(max_length=4096)
    bits: Annotated[StrictInt, Field(ge=1, le=12)] = 5


class Group(Input):
    task: Literal["group_testing"]
    table: BooleanTable
    shots: Annotated[StrictInt, Field(ge=1, le=128)] = 16
    seed: Seed = 0


Request = Annotated[
    Cut
    | Independent
    | Pack
    | Spin
    | Nitrogen
    | Sampling
    | Backtracking
    | Polynomial
    | Simon
    | Amplitude
    | Group,
    Field(discriminator="task"),
]
ADAPTER = TypeAdapter(Request)
EXAMPLES = {
    "backtracking": dict(n=3, clauses=[[1, 2], [-1, 3], [-2, 3], [-1, -2]]),
    "polynomial_learning": dict(table=[0, 0, 0, 1, 1, 1, 1, 0], degree=2),
    "simon": dict(table=[7, 2, 9, 1, 2, 7, 1, 9], shots=16, seed=8),
    "amplitude_estimation": dict(amplitudes=[1.0, 1.0, 1.0, 1.0], good=[3], bits=5),
    "group_testing": dict(table=[0, 1, 0, 1, 1, 1, 1, 1], shots=16, seed=1),
    "maxcut": dict(n=4, edges=[[0, 1, 1], [1, 2, 2], [2, 3, 1], [3, 0, 2]], shots=64),
    "independent_set": dict(n=5, edges=[[0, 1], [1, 2], [2, 3], [3, 4]]),
    "knapsack": dict(
        values=[9, 7, 5], weights=[[4, 3, 2], [1, 3, 1]], capacity=[6, 4], shots=128
    ),
    "spin": dict(n=32, times=[0.0, 0.25, 0.5, 1.0]),
    "nitrogen": dict(bond_angstrom=1.1),
    "rcs": dict(n=16, family="cycle", shots=100, seed=42),
}


def catalog() -> dict[str, object]:
    """Discover the request schema and all runnable offline examples."""
    return dict(
        schema=ADAPTER.json_schema(),
        examples={k: dict(task=k, **deepcopy(EXAMPLES[k])) for k in TASKS},
    )


def example(task: Task) -> dict[str, object]:
    """Solve an offline example. No comparison to archived hardware."""
    if task not in TASKS:
        raise ValueError("Unknown task")
    return solve({"task": task, **EXAMPLES[task]})


def _sample(r):
    if r.family != "custom" and r.gates:
        raise ValueError("Gates require family=custom")
    if r.family == "custom":
        ops = tuple(
            Wire(g.q, complex(*g.a), complex(*g.b))
            if isinstance(g, Transfer)
            else Parity(g.q, g.other, complex(*g.d))
            for g in r.gates
        )
        circuit = Circuit(r.n, ops, tuple(range(r.n)), len(ops))
    elif r.family == "clique":
        circuit = complete(r.n)
    else:
        if r.n % 2 or (r.family == "cycle" and r.n < 4):
            raise ValueError("Pairs need even n, cycles need even n >= 4")
        circuit = paired(r.n, r.family == "cycle")
    plan = compile_exact(circuit, cells=r.cells)
    if isinstance(plan, Plan) and plan.h > 20:
        raise ValueError(
            f"{plan.h} residual bits require 2^{plan.h} paths per score. Use compile_exact directly for unrestricted runs."
        )
    words, stats = plan.draw(r.seed, r.shots)
    stats.setdefault("method", "general")
    return dict(
        counts=dict(Counter(format(w, f"0{r.n}b") for w in words)),
        stats=stats,
        distribution="normalized min(2^n P, 8)",
    )


def solve(request: dict | Request) -> dict[str, object]:
    """Solve one user-supplied instance. Inputs are described by catalog()."""
    r = ADAPTER.validate_python(request)
    if isinstance(r, (Cut, Independent)):
        if any(u == v or max(u, v) >= r.n for u, v, *_ in r.edges):
            raise ValueError("Edges need distinct zero-based vertices below n")
        if isinstance(r, Cut):
            result = maxcut(r.n, r.edges, r.seed, r.shots)
        else:
            result = independent_set(r.n, r.edges, r.seed)
    elif isinstance(r, Pack):
        if len(r.weights) != len(r.capacity) or any(
            len(row) != len(r.values) for row in r.weights
        ):
            raise ValueError("Use one weight row per capacity and one column per item")
        result = knapsack(
            np.array(r.values),
            np.array(r.weights),
            np.array(r.capacity),
            r.seed,
            r.shots,
        )
    elif isinstance(r, Spin):
        if r.n % 2:
            raise ValueError("Use an even number of spins")
        # Limit the dense covariance workspace independently of the time grid.
        step = max(1, 65536 // (r.n * r.n))
        result = dict(
            times=r.times,
            magnetization=[
                float(x)
                for i in range(0, len(r.times), step)
                for x in simulation(r.n, np.array(r.times[i : i + step]))
            ],
        )
    elif isinstance(r, Nitrogen):
        from .chemistry import nitrogen

        result = nitrogen(r.bond_angstrom)
    elif isinstance(r, Backtracking):
        result = discovery.backtracking(r.n, r.clauses, r.bits)
    elif isinstance(r, Polynomial):
        result = discovery.polynomial_learning(r.table, r.degree)
    elif isinstance(r, Simon):
        result = discovery.simon(r.table, r.shots, r.seed)
    elif isinstance(r, Amplitude):
        result = discovery.amplitude_estimation(r.amplitudes, r.good, r.bits)
    elif isinstance(r, Group):
        result = discovery.group_testing(r.table, r.shots, r.seed)
    else:
        result = _sample(r)
    return dict(task=r.task, mode="solve", **result)
