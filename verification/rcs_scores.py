"""Capture each numerical contraction once for paired sampler replays."""

import gzip
import json
import sys
from pathlib import Path
from unittest.mock import patch

from faqe.circuits import archive


def capture(directory, index):
    directory.mkdir(exist_ok=True, parents=True)
    sample = archive.sample
    for width in range(12, 33, 4):
        case = {}

        def record(score, size, seed, count):
            queries = []

            def evaluate(word):
                p = float(score(word))
                queries.append((word, p))
                if len(queries) in (1, 10) or len(queries) % 100 == 0:
                    print(width, index, len(queries), flush=True)
                return p

            result = sample(evaluate, size, seed, count)
            case.update(size=size, seed=seed, count=count, inputs=queries)
            return result

        with patch.object(archive, "sample", record):
            (row,) = archive.circuits(width, indices=[index])
        print(row, flush=True)
        case["row"] = row
        with gzip.open(directory / f"{width}-{index}.json.gz", "wt") as f:
            json.dump(case, f, allow_nan=False)


if __name__ == "__main__":
    capture(Path(sys.argv[1]), int(sys.argv[2]))
