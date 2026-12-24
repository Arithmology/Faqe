"""Judge published results of quantum hardware. Needs only Python and the FAQE executable.

claims.json holds answers to independent-set problems in QOBLIB, the Quantum Optimization
Benchmarking Library. A claim with a commit of its own comes from a submission that QOBLIB
had not accepted yet. neutral-atoms.json holds the largest independent set that each
machine measured in arXiv 2511.22967. FAQE judges each one, and proof.py confirms the
verdict without FAQE. The first run downloads the graphs.

python verification/claims.py
"""

import json
import os
import subprocess
import time
from concurrent.futures import ProcessPoolExecutor
from hashlib import sha256
from pathlib import Path
from urllib.request import urlopen

from proof import check

HERE = Path(__file__).resolve().parent
FAQE = HERE.parent / "target/release/faqe"
CACHE = Path(os.environ.get("FAQE_CACHE", "~/.cache/faqe")).expanduser()
GRAPHS = {
    "claims.json": "07-independentset/instances/{}.gph",
    "neutral-atoms.json": "Data/Problems/{}.json",
}


def fetch(url):
    # GitHub now and then turns down requests from a busy address. Users report about a minute.
    for wait in (5, 20, 60):
        try:
            return urlopen(url, timeout=60).read()
        except OSError:
            time.sleep(wait)
    return urlopen(url, timeout=60).read()


def load(repository, commit, source, digest):
    path = CACHE / repository.split("/")[1].lower() / Path(source).name
    data = path.read_bytes() if path.exists() else b""
    if sha256(data).hexdigest() != digest:
        url = f"https://raw.githubusercontent.com/{repository}/{commit}/{source}"
        data = fetch(url)
        if sha256(data).hexdigest() != digest:
            raise ValueError(f"{url} has changed")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    if path.suffix == ".json":
        graph = json.loads(data)
        n, edges = len(graph["pos"]), graph["edges"]
    else:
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


def origin(claim):
    return claim.get("machine", "Open" if "commit" in claim else "Accepted")


def main():
    verdicts = {}
    for file, source in GRAPHS.items():
        data = json.loads((HERE / file).read_text())
        graphs = {
            name: load(data["repository"], data["commit"], source.format(name), digest)
            for name, digest in data["graphs"].items()
        }
        cases = [
            dict(
                request=graphs[claim["graph"]],
                claim=dict(answer=claim["answer"], value=claim["value"]),
            )
            for claim in data["claims"]
        ]
        with ProcessPoolExecutor() as pool:
            rulings = [*pool.map(judge, cases)]
        origins = sorted({origin(claim) for claim in data["claims"]})
        sizes = {(name, group): [] for name in graphs for group in origins}
        largest = {}
        for claim, ruling in zip(data["claims"], rulings):
            sizes[claim["graph"], origin(claim)].append(claim["value"])
            verdicts.setdefault(origin(claim), []).append(ruling["verdict"])
            # Without a proof, the graph may have a set that is larger still.
            least = "" if ruling["proof"] else "at least "
            largest[claim["graph"]] = f"{least}{ruling['best']}"
        rows = [
            ["Graph", "Vertices", "Edges", "Largest set", *origins],
            ["---", "---:", "---:", "---:", *("---" for _ in origins)],
        ]
        for name, graph in graphs.items():
            n, m = graph["n"], len(graph["edges"])
            claimed = [sorted(sizes[name, group], reverse=True) for group in origins]
            claimed = [", ".join(map(str, found)) or "–" for found in claimed]
            rows.append([name, f"{n:,}", f"{m:,}", largest[name], *claimed])
        # The neutral-atom graphs have no name but their number of vertices.
        unnamed = all(name.isdigit() for name in graphs)
        for row in rows:
            print("|", " | ".join(row[unnamed:]), "|")
        print()
    print("| From | Results | Best possible | Beaten |")
    print("|---|---:|---:|---:|")
    verdicts["All"] = sum(verdicts.values(), [])
    for group, found in verdicts.items():
        best, beaten = found.count("best_possible"), found.count("beaten")
        print(f"| {group} | {len(found)} | {best} | {beaten} |")


if __name__ == "__main__":
    main()
