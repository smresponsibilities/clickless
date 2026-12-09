#!/usr/bin/env python3
"""Recheck the exact package candidate bundle on the consuming runner."""
import argparse
import hashlib
import json
from pathlib import Path
from prepare_distribution import NAMES, render, STABLE, REPO, list_releases, assets


def verify(root, version, public=False):
    if not STABLE.fullmatch("v" + version):
        raise ValueError("Invalid version")
    proof = json.loads((root / "provenance.json").read_text())
    if proof["version"] != version or proof["tag"] != "v" + version:
        raise ValueError("Candidate version mismatch")
    if (root / "version.txt").read_text().strip() != version:
        raise ValueError("Version marker mismatch")
    if set(proof["assets"]) != set(NAMES):
        raise ValueError("Unexpected asset set")
    if public:
        releases = [r for r in list_releases() if r.get("tag_name") == "v" + version]
        if len(releases) != 1:
            raise ValueError("Expected exactly one matching public release")
        official = assets(releases[0])
    for name, entry in proof["assets"].items():
        if entry["url"] != f"https://github.com/{REPO}/releases/download/v{version}/{name}":
            raise ValueError("Wrong asset URL")
        if type(entry["size"]) is not int or entry["size"] <= 0:
            raise ValueError("Wrong asset size")
        if public and (official[name]["size"] != entry["size"] or
                       official[name]["digest"] != "sha256:" + entry["sha256"] or
                       official[name]["browser_download_url"] != entry["url"]):
            raise ValueError(f"Published asset metadata changed: {name}")
    files = render(version, {n: v["sha256"] for n, v in proof["assets"].items()})
    expected = set(files) | {"version.txt", "provenance.json"}
    actual = set()
    for item in root.rglob("*"):
        if item.is_symlink():
            raise ValueError("Candidate bundle contains a symlink")
        if item.is_file():
            actual.add(item.relative_to(root).as_posix())
    if actual != expected:
        raise ValueError("Unexpected files in candidate bundle")
    if set(proof["candidate_sha256"]) != set(files):
        raise ValueError("Unexpected candidate set")
    for name, content in files.items():
        data = (root / name).read_bytes()
        if data != content.encode() or hashlib.sha256(data).hexdigest() != proof["candidate_sha256"][name]:
            raise ValueError(f"Candidate changed: {name}")
    print("Candidate bundle verified", version)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("version")
    parser.add_argument("--public", action="store_true")
    args = parser.parse_args()
    verify(args.root, args.version, public=args.public)
