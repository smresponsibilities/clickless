#!/usr/bin/env python3
"""Bind an already verified native bundle to its checkout, CPU and bytes."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import tempfile

ARCHIVE = "Clickless-macos.zip"
PROOF = "native-proof.json"
ARCHES = ("ARM64", "X64")


def bounded_text(path, limit):
    with path.open("rb") as stream:
        data = stream.read(limit + 1)
    if len(data) > limit:
        raise ValueError(f"{path.name}: exceeds proof size limit")
    return data.decode("ascii")


def evidence(directory, arch, source):
    if arch not in ARCHES or not re.fullmatch(r"[0-9a-f]{40}", source):
        raise ValueError("invalid native macOS architecture or checkout")
    checksum = bounded_text(directory / (ARCHIVE + ".sha256"), 128)
    match = re.fullmatch(r"([0-9a-f]{64})  " + re.escape(ARCHIVE) + r"\n", checksum)
    if not match:
        raise ValueError("checksum must name the expected native macOS ZIP exactly once")
    digest = hashlib.sha256()
    with (directory / ARCHIVE).open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    observed = digest.hexdigest()
    if observed != match[1]:
        raise ValueError("native macOS ZIP checksum mismatch")
    return {"architecture": arch, "checkout": source, "sha256": observed}


def check(directory, arch, source, *, record=False):
    expected = evidence(directory, arch, source)
    proof = directory / PROOF
    if record:
        proof.write_text(json.dumps(expected, sort_keys=True) + "\n", encoding="ascii")
        return
    # Compare against the canonical record: reject duplicate fields and
    # any added, missing, or differently encoded metadata.
    if bounded_text(proof, 1024) != json.dumps(expected, sort_keys=True) + "\n":
        raise ValueError("native macOS proof does not bind this architecture, checkout and ZIP")


def self_test():
    with tempfile.TemporaryDirectory() as tmp:
        directory = Path(tmp)
        archive = directory / ARCHIVE
        checksum = directory / (ARCHIVE + ".sha256")
        archive.write_bytes(b"test bytes, not an app bundle")
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        checksum.write_text(f"{digest}  {ARCHIVE}\n", encoding="ascii")
        source = "a" * 40
        check(directory, "ARM64", source, record=True)
        check(directory, "ARM64", source)
        good = (directory / PROOF).read_text(encoding="ascii")
        for arch, revision, proof, hash_line, bytes_ in (
            ("X64", source, good, None, None),
            ("ARM64", "b" * 40, good, None, None),
            ("ARM64", source, None, None, None),
            ("ARM64", source, good, f"{digest}  unrelated.zip\n", None),
            ("ARM64", source, good, None, b"mutated"),
            ("ARM64", source, good.replace('"sha256":', '"sha256": "a", "sha256":'), None, None),
            ("ARM64", source, good, "\n".join([f"{digest}  {ARCHIVE}"] * 2) + "\n", None),
        ):
            if proof is None:
                (directory / PROOF).unlink()
            else:
                (directory / PROOF).write_text(proof, encoding="ascii")
            checksum.write_text(hash_line or f"{digest}  {ARCHIVE}\n", encoding="ascii")
            archive.write_bytes(bytes_ or b"test bytes, not an app bundle")
            try:
                check(directory, arch, revision)
            except (OSError, ValueError):
                continue
            raise AssertionError("invalid native macOS proof unexpectedly verified")
    print("Native Mac artifact contract: valid proof accepted; 7 invalid proofs rejected")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("record", "verify", "self-test"))
    parser.add_argument("directory", type=Path, nargs="?")
    parser.add_argument("--arch", choices=ARCHES)
    parser.add_argument("--source")
    args = parser.parse_args()
    if args.mode == "self-test":
        self_test()
        return
    if not all((args.directory, args.arch, args.source)):
        parser.error("record and verify require directory, --arch and --source")
    try:
        check(args.directory, args.arch, args.source, record=args.mode == "record")
    except (ValueError, OSError) as exc:
        parser.exit(1, f"NATIVE-MAC-BUNDLE-FAIL: {exc}\n")


if __name__ == "__main__":
    main()
