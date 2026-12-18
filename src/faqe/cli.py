"""Small JSON front end to the Python API."""

import argparse
import json
import subprocess
import sys

from .api import catalog, example, solve
from .benchmarks import TASKS, benchmark


def main():
    parser = argparse.ArgumentParser(prog="faqe")
    sub = parser.add_subparsers(dest="action", required=True)
    sub.add_parser("catalog", help="Print the input schema and all examples")
    sub.add_parser("solve", help="Read a single JSON request from stdin")
    demo = sub.add_parser("example", help="Run offline examples")
    demo.add_argument("task", choices=(*TASKS, "all"), nargs="?", default="all")
    bench = sub.add_parser(
        "benchmark",
        help="Run benchmarks, downloading verified inputs if needed",
    )
    bench.add_argument("task", choices=(*TASKS, "discovery", "all"))
    bench.add_argument("--width", type=int, choices=range(12, 33, 4))
    bench.add_argument(
        "--backend", choices=("auto", "numpy", "metal", "statevector"), default="auto"
    )
    args = parser.parse_args()
    try:
        if args.action == "catalog":
            answer = catalog()
        elif args.action == "solve":
            answer = solve(json.load(sys.stdin))
        else:

            def execute(task):
                if args.action == "example":
                    return example(task)
                if task != "rcs" and args.task == "all":
                    return benchmark(task)
                return benchmark(task, width=args.width, backend=args.backend)

            answer = (
                [execute(t) for t in TASKS]
                if args.task == "all"
                else execute(args.task)
            )
        print(json.dumps(answer, allow_nan=False))
    except (
        ValueError,
        RuntimeError,
        ArithmeticError,
        OSError,
        subprocess.CalledProcessError,
    ) as error:
        print(json.dumps({"error": str(error)}), file=sys.stderr)
        return 2
    return 0
