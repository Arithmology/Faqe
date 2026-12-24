"""Freeze generated inputs and measured aggregates from 0.2.4, never FAQE answers."""

import gzip
import json
from pathlib import Path

from faqe import catalog
from faqe import discovery_benchmarks as db

ROOT = Path(__file__).resolve().parents[1]


def schema():
    """The 0.2.4 catalog with every request field added since."""
    data = catalog()
    data["schema"]["$defs"]["Cut"]["properties"]["refine"] = dict(
        default=True, title="Refine", type="boolean"
    )
    return data


def export():
    aria = db._simon()
    forte = db._amplitude()
    circuits = {}
    for row in forte["runs"]:
        name = row["circuit"]
        if name not in circuits:
            n = int(name[3:5])
            circuits[name] = dict(
                state=db._forte_state(name, n), bits=n - 2, repetitions=0
            )
        circuits[name]["repetitions"] += 1
    return dict(
        sudoku=[db._sudoku(i)[0][1] for i in range(1, 10)],
        cnfs=list(db._cnfs()),
        nonlinear=[
            [args[0].tolist(), args[1], target] for args, target in db._nonlinear()
        ],
        varied=[[args[0], args[1], args[2], target] for args, target in db._varied()],
        aria=[r["hardware"] for r in aria["runs"]],
        forte=list(circuits.values()),
        forte_hardware=forte["hardware"],
        forte_shots=forte["shots"],
        offgrid=[v.tolist() for v in db._off_grid()],
    )


if __name__ == "__main__":
    data = json.dumps(export(), allow_nan=False, separators=(",", ":")).encode()
    (ROOT / "rust/discovery.json.gz").write_bytes(gzip.compress(data, mtime=0))
    (ROOT / "rust/catalog.json").write_text(json.dumps(schema(), indent=2) + "\n")
