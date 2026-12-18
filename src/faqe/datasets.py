"""Immutable data manifest. Never execute upstream files or deserialize pickle."""

import json
import os
import tempfile
from hashlib import file_digest
from pathlib import Path
from urllib.request import urlopen

DATA = Path(__file__).with_name("data")
SOURCES = json.loads((DATA / "sources.json").read_text())
PACKED = json.loads((DATA / "packed.json").read_text())


def cache():
    return Path(os.environ.get("FAQE_CACHE", Path.home() / ".cache" / "faqe"))


def verify(path, expected):
    with path.open("rb") as f:
        if file_digest(f, "sha256").hexdigest() != expected:
            raise ValueError(
                f"Checksum failed for {path.name}. Remove this cache entry and retry."
            )
    return path


def fetch(name):
    meta = SOURCES[name]
    dest = cache() / name
    if dest.exists():
        return verify(dest, meta["sha256"])
    dest.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        target = Path(tmp) / name
        with urlopen(meta["url"], timeout=120) as stream, target.open("wb") as file:
            size = 0
            while chunk := stream.read(1 << 20):
                size += len(chunk)
                if size > meta["bytes"]:
                    raise ValueError(f"Unexpected size for {name}")
                file.write(chunk)
        verify(target, meta["sha256"]).replace(dest)
    return dest


def lattice(i):
    name = f"{i}.bin"
    dest = cache() / "compact" / name
    if dest.exists():
        return verify(dest, PACKED[name])
    import numpy as np
    from scipy.io import loadmat

    original = fetch(f"Exp{i}.mat")
    a = loadmat(original, variable_names=["fluodigreshape"])["fluodigreshape"]
    if a.shape[:2] != (198, 2) or not np.isin(a, [0, 1]).all():
        raise ValueError("Invalid KAIST data")
    a = a.transpose(2, 1, 0).reshape(-1, 2, 11, 18).astype(np.uint16)
    a[:, 1] = a[:, 0] * (1 - a[:, 1])
    packed = (a * (1 << np.arange(11))[:, None]).sum(axis=2).astype("<u2")
    dest.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        path = Path(tmp) / name
        packed.tofile(path)
        verify(path, PACKED[name]).replace(dest)
    return dest
