#!/usr/bin/env python3
"""Recheck the exact package candidate bundle on the consuming runner."""
import hashlib
import json
import sys
from pathlib import Path
from prepare_distribution import NAMES, render, STABLE, REPO


def verify(root, version):
    if not STABLE.fullmatch("v" + version):
        raise ValueError("Invalid version")
    proof = json.loads((root / "provenance.json").read_text())
    if proof["version"] != version or proof["tag"] != "v" + version:
        raise ValueError("Candidate version mismatch")
    if (root / "version.txt").read_text().strip() != version:
        raise ValueError("Version marker mismatch")
    if set(proof["assets"]) != set(NAMES):
        raise ValueError("Unexpected asset set")
    for name, entry in proof["assets"].items():
        if entry["url"] != f"https://github.com/{REPO}/releases/download/v{version}/{name}":
            raise ValueError("Wrong asset URL")
        if type(entry["size"]) is not int or entry["size"] <= 0:
            raise ValueError("Wrong asset size")
    files = render(version, {n: v["sha256"] for n, v in proof["assets"].items()})
    if set(proof["candidate_sha256"]) != set(files):
        raise ValueError("Unexpected candidate set")
    for name, content in files.items():
        data = (root / name).read_bytes()
        if data != content.encode() or hashlib.sha256(data).hexdigest() != proof["candidate_sha256"][name]:
            raise ValueError(f"Candidate changed: {name}")
    print("Candidate bundle verified", version)


if __name__ == "__main__":
    verify(Path(sys.argv[1]), sys.argv[2])
