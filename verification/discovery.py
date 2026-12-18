"""Regression checks on the installed wheel and pinned archives. Requires network on first run."""

import json
import subprocess
from math import isclose

report = json.loads(subprocess.check_output(["faqe", "benchmark", "discovery"]))
results = {row["task"]: row for row in report["results"]}
assert len(results) == 5
aria = results["simon"]
assert aria["evidence"] == "measured" and aria["shots"] == 180400
assert len(aria["runs"]) == aria["cases"] == 22
assert isclose(aria["diagnostics"]["valid"]["hardware"], 0.8386529933481153)
assert aria["diagnostics"]["valid"]["local"] == 1
assert aria["diagnostics"]["agreement"]["hardware"] > aria["hardware"]
assert aria["local"] > 0.99
forte = results["amplitude_estimation"]
assert forte["evidence"] == "measured" and forte["shots"] == 55000
assert forte["circuits"] == 9 and len(forte["runs"]) == 22
assert isclose(forte["hardware"], 0.2725595029918674)
assert isclose(forte["local"], 0.0004665136950756304)
assert max(row["ideal_max_delta"] for row in forte["runs"]) < 1e-6
for name in ("polynomial_learning", "group_testing"):
    assert results[name]["evidence"] == "special_case"
    assert results[name]["controls"]["hardware"] is None
walk = results["backtracking"]
assert walk["hardware"] is None and walk["cases"] == 9 and walk["local"] == 1
print(json.dumps(report, allow_nan=False, indent=2))
