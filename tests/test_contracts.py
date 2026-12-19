"""Every new catalog entry ships a specification, a Rust kernel and its checks."""

import subprocess
from pathlib import Path

import pytest

from faqe import native
from faqe.benchmarks import TASKS

ROOT = Path(__file__).resolve().parents[1]
KERNELS = Path(native.__file__).parent / "kernels"
CONTRACTS = ROOT / "verification/contracts"
SPECS = ROOT / "docs/algorithms"

# Frozen pre-standard tasks. Remove names on migration. Never add new names.
LEGACY = {
    "knapsack",
    "spin",
    "nitrogen",
    "rcs",
    "backtracking",
    "polynomial_learning",
    "simon",
    "amplitude_estimation",
    "group_testing",
}
REQUIRED = set(TASKS) - LEGACY


def test_inventory(tmp_path):
    for directory, suffix in ((SPECS, "md"), (KERNELS, "rs"), (CONTRACTS, "rs")):
        assert {file.stem for file in directory.glob(f"*.{suffix}")} == REQUIRED

    # Ask rustc which kernels the installed backends actually import.
    modules = set()
    for entry in KERNELS.parent.glob("*.rs"):
        subprocess.run(
            [
                "rustc",
                "--edition=2021",
                "-Funsafe-code",
                "--emit=dep-info,metadata",
                "--out-dir",
                tmp_path,
                entry.name,
            ],
            cwd=entry.parent,
            check=True,
        )
        deps = (tmp_path / f"{entry.stem}.d").read_text().splitlines()[0]
        modules.update(deps.split())
    assert {f"kernels/{task}.rs" for task in REQUIRED} <= modules


@pytest.mark.parametrize("task", sorted(REQUIRED))
def test_contract(task, tmp_path):
    spec = (SPECS / f"{task}.md").read_text()
    sections = dict(section.split("\n", 1) for section in spec.split("\n## ")[1:])
    for name in (
        "Inputs",
        "Guarantees",
        "Invariant",
        "Termination",
        "Storage",
        "Evidence",
    ):
        assert sections.get(name, "").strip(), f"{task} needs a {name} section"

    kernel = KERNELS / f"{task}.rs"
    source = ROOT / "src/faqe/native/kernels" / kernel.name
    assert kernel.read_bytes() == source.read_bytes()
    assert "#![forbid(unsafe_code)]" in source.read_text()
    harness = CONTRACTS / kernel.name
    rust = harness.read_text()
    assert "#![no_std]" in rust
    assert f'#[path = "../../src/faqe/native/kernels/{task}.rs"]' in rust

    binary = tmp_path / task
    subprocess.run(
        [
            "rustc",
            "--edition=2021",
            "-Funsafe-code",
            "-Cdebug-assertions=yes",
            "-Coverflow-checks=yes",
            "-O",
            "--test",
            harness,
            "-o",
            binary,
        ],
        check=True,
    )
    tests = subprocess.check_output([binary, "--list"], text=True).splitlines()
    assert "oracle: test" in tests
    subprocess.run([binary, "--include-ignored"], check=True)
