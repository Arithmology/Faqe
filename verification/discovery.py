"""Regression checks on the installed wheel and pinned archives. Requires network on first run."""

import json
import subprocess
from math import isclose, isfinite
from typing import get_args

from faqe.benchmarks import DiscoveryTask

report = json.loads(subprocess.check_output(["faqe", "benchmark", "discovery"]))
results = {row["task"]: row for row in report["results"]}
assert len(results) == len(report["results"]) and set(results) == set(
    get_args(DiscoveryTask)
)
for row in results.values():
    assert row["scope"] and row["metric"] and row["source"] and row["reference_method"]
    assert row["cases"] > 0 and isfinite(row["local"]) and isfinite(row["reference"])
    assert row["evidence"] in {"measured", "special_case", "no_matching_hardware"}
    if row["evidence"] == "no_matching_hardware":
        assert row["hardware"] is None
    else:
        assert isfinite(row["hardware"])
    if row["evidence"] == "measured":
        assert row["shots"] > 0 and len(row["runs"]) == row["cases"]

aria = results["simon"]
assert aria["evidence"] == "measured" and aria["shots"] == 180400
assert len(aria["runs"]) == aria["cases"] == 22
assert isclose(aria["diagnostics"]["valid"]["hardware"], 0.8386529933481153)
assert aria["diagnostics"]["valid"]["local"] == 1
assert isclose(aria["diagnostics"]["agreement"]["hardware"], 0.7395514474937908)
assert isclose(aria["hardware"], 0.1374312977486688)
assert isclose(aria["local"], 0.999711719198917)
assert aria["controls"]["local"] == aria["controls"]["reference"] == 1
forte = results["amplitude_estimation"]
assert forte["evidence"] == "measured" and forte["shots"] == 55000
assert forte["circuits"] == 9 and len(forte["runs"]) == 22
assert isclose(forte["hardware"], 0.2725595029918674)
assert isclose(forte["local"], 0.0004665136950756304)
assert max(row["ideal_max_delta"] for row in forte["runs"]) < 1e-6
assert isclose(forte["controls"]["local"], 0.04415272083260249)
for name in ("polynomial_learning", "group_testing"):
    assert results[name]["local"] == results[name]["reference"] == 1
    assert results[name]["evidence"] == "special_case"
    assert results[name]["controls"]["hardware"] is None
assert results["polynomial_learning"]["hardware"] == 0.78
assert results["polynomial_learning"]["controls"]["local"] == 1
group = results["group_testing"]
assert isclose(group["hardware"], 0.5533333333333333)
assert group["controls"]["local"] == 3951 / 3952
assert group["initial_control"]["local"] == 245 / 247
walk = results["backtracking"]
assert walk["controls"]["verified_witnesses"] == walk["controls"]["satisfiable"] == 58
assert walk["controls"]["detector_errors"] == 0
assert walk["hardware"] is None and walk["cases"] == 9 and walk["local"] == 1
print(json.dumps(report, allow_nan=False, indent=2))
