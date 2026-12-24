"""Judge published claims of quantum hardware. Needs only Python and the FAQE executable.

The claims are answers to independent-set problems in QOBLIB, the Quantum Optimization
Benchmarking Library. FAQE judges each one, and proof.py confirms the verdict without FAQE.
The first run downloads the graphs.

python verification/claims.py
"""

import json
import os
import subprocess
import time
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from hashlib import sha256
from pathlib import Path
from urllib.request import urlopen

from proof import check

HERE = Path(__file__).resolve().parent
FAQE = HERE.parent / "target/release/faqe"
CACHE = Path(os.environ.get("FAQE_CACHE", "~/.cache/faqe")).expanduser() / "qoblib"


def fetch(url):
    # GitHub now and then turns down requests that come from a busy address.
    for wait in (1, 5, 25):
        try:
            return urlopen(url, timeout=60).read()
        except OSError:
            time.sleep(wait)
    return urlopen(url, timeout=60).read()


def load(name, url, digest):
    path = CACHE / name
    data = path.read_bytes() if path.exists() else b""
    if sha256(data).hexdigest() != digest:
        data = fetch(url)
        if sha256(data).hexdigest() != digest:
            raise ValueError(f"{url} has changed")
        CACHE.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    # A line "p edge n m" and one line "e u v" for each edge, with vertices from 1.
    rows = [line.split() for line in data.decode().splitlines()]
    (n,) = [int(row[2]) for row in rows if row[:1] == ["p"]]
    edges = [[int(v) - 1 for v in row[1:]] for row in rows if row[:1] == ["e"]]
    return dict(task="independent_set", n=n, edges=edges)


def judge(case):
    done = subprocess.run(
        [FAQE, "judge"],
        input=json.dumps(case).encode(),
        stdout=subprocess.PIPE,
        check=True,
    )
    ruling = json.loads(done.stdout)
    # This raises an error unless the verdict follows from the claim and FAQE's proof.
    check(case, ruling)
    return ruling


def main():
    data = json.loads((HERE / "claims.json").read_text())
    root = f"https://raw.githubusercontent.com/{data['repository']}/{data['commit']}"
    graphs = {
        name: load(
            f"{name}.gph", f"{root}/07-independentset/instances/{name}.gph", digest
        )
        for name, digest in data["graphs"].items()
    }
    claims = data["claims"]
    cases = [
        dict(
            request=graphs[claim["graph"]],
            claim=dict(answer=claim["answer"], value=claim["value"]),
        )
        for claim in claims
    ]
    with ProcessPoolExecutor() as pool:
        rulings = [*pool.map(judge, cases)]
    sizes = {name: [] for name in graphs}
    best = {}
    for claim, ruling in zip(claims, rulings):
        sizes[claim["graph"]].append(claim["value"])
        best[claim["graph"]] = ruling["best"]
    print("| Graph | Vertices | Edges | Largest set | Claimed sizes |")
    print("|---|---:|---:|---:|---|")
    for name, graph in graphs.items():
        claimed = ", ".join(map(str, sorted(sizes[name], reverse=True)))
        n, m = graph["n"], len(graph["edges"])
        print(f"| {name} | {n} | {m:,} | {best[name]} | {claimed} |")
    verdicts = Counter(ruling["verdict"] for ruling in rulings)
    print(f"\n{len(claims)} claims: {dict(verdicts)}")


if __name__ == "__main__":
    main()
