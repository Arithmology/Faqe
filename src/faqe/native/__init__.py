"""Build only bundled sources, into a private directory for this process."""

import atexit
import shutil
import subprocess
import tempfile
from functools import lru_cache
from pathlib import Path


@lru_cache(maxsize=None)
def executable(name):
    if name in {"baseline", "mis"}:
        compiler = "rustc"
        options = ["--edition", "2021", "-Funsafe-code", "-O", name + ".rs"]
    elif name == "batch":
        compiler = "c++"
        options = ["-std=c++17", "-O3", "-shared", "-fPIC", "batch.cpp"]
    elif name in {"stream", "wire", "metal"}:
        compiler = "clang++"
        options = [
            "-O3",
            "-ffast-math",
            "-fobjc-arc",
            "-framework",
            "Foundation",
            "-framework",
            "Metal",
            "-std=c++17",
            name + ".mm",
        ]
        if name == "metal":
            options.remove("-ffast-math")
    else:
        raise ValueError("Unknown native kernel")
    if not shutil.which(compiler):
        raise RuntimeError(f"This backend requires {compiler}")
    directory = tempfile.mkdtemp(prefix="faqe-")
    atexit.register(shutil.rmtree, directory, ignore_errors=True)
    target = Path(directory) / name
    subprocess.run(
        [compiler, *options, "-o", str(target)], cwd=Path(__file__).parent, check=True
    )
    return target
