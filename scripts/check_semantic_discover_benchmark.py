#!/usr/bin/env python3
"""Gate the real 50-control WinForms journey, not trace-only/UIA timings."""

from __future__ import annotations

import argparse
import io
import json
import math
from pathlib import Path
import sys

from check_semantic_mixed_dpi import HEX40, HEX64, strict_object

MAX_BYTES = 256 * 1024
SAMPLE_COUNT = 20
CONTROL_COUNT = 50
P95_LIMIT_MS = 500


def read_receipt(stream):
    raw = stream.read(MAX_BYTES + 1)
    if len(raw) > MAX_BYTES:
        raise ValueError("Discover receipt exceeds its byte cap")
    encoding = "utf-16" if raw.startswith((b"\xff\xfe", b"\xfe\xff")) else "utf-8-sig"
    return json.loads(raw.decode(encoding), object_pairs_hook=strict_object)


def valid_duration(value):
    return type(value) in (int, float) and 0 < value <= 5_000


def check_identity(doc, expected_sha, expected_binary, expected_tree, expected_pr_head):
    if (any(not HEX40.fullmatch(value) for value in (expected_sha, expected_tree))
            or not HEX64.fullmatch(expected_binary)
            or (expected_pr_head is not None and (not HEX40.fullmatch(expected_pr_head)
                                                  or expected_pr_head == expected_sha))):
        raise ValueError("invalid expected Discover checkout, tree, PR head or executable hashes")
    if not isinstance(doc, dict):
        raise ValueError("Discover receipt is not an object")
    if (doc.get("commit") != expected_sha or doc.get("checkout_tree") != expected_tree
            or "pr_head" not in doc or doc["pr_head"] != expected_pr_head
            or doc.get("executable_sha256") != expected_binary):
        raise ValueError("Discover receipt does not bind the actual checkout, tree, PR head and executable")


def check_cold_readiness(doc, *identity):
    check_identity(doc, *identity)
    if (type(doc.get("schema_version")) is not int or doc["schema_version"] != 2
            or type(doc.get("fixture_controls")) is not int or doc["fixture_controls"] != 1
            or doc.get("oracle_stage") != "passed" or type(doc.get("click_count")) is not int
            or doc["click_count"] != 0
            or any(not valid_duration(doc.get(key))
                   for key in ("activation_to_visible_ms", "selection_to_move_ms"))):
        raise ValueError("missing successful single-control cold Discover and exact-move readiness")


def check_receipt(doc, *identity):
    check_identity(doc, *identity)
    for key, value in {
        "schema_version": 2, "fixture_controls": CONTROL_COUNT, "attempts_planned": SAMPLE_COUNT,
        "polling_interval_ms": 20, "click_count": 0,
    }.items():
        if type(doc.get(key)) is not int or doc[key] != value:
            raise ValueError(f"invalid Discover fixture witness: {key}")
    if doc.get("runner") != "Windows":
        raise ValueError("Discover must run on Windows")
    attempts = doc.get("attempts")
    samples = doc.get("samples")
    if not isinstance(attempts, list) or not isinstance(samples, list):
        raise ValueError("missing Discover attempt or sample list")
    if (type(doc.get("completed")) is not int or doc["completed"] != SAMPLE_COUNT
            or len(attempts) != SAMPLE_COUNT or len(samples) != SAMPLE_COUNT):
        raise ValueError(f"incomplete Discover journey: {len(samples)}/{SAMPLE_COUNT} successful samples")
    times = []
    for index, (sample, attempt) in enumerate(zip(samples, attempts), 1):
        for row in (sample, attempt):
            if not isinstance(row, dict) or type(row.get("sample")) is not int or row["sample"] != index:
                raise ValueError(f"missing, repeated, or reordered Discover sample {index}")
        if attempt.get("oracle_stage") != "passed":
            raise ValueError(f"Discover sample {index} did not paint all badges and move exactly")
        if attempt.get("overlay_after_move") != "none":
            raise ValueError(f"Discover sample {index} left badges, a status notice or an unknown overlay")
        for key in ("activation_to_visible_ms", "selection_to_move_ms"):
            value, observed = sample.get(key), attempt.get(key)
            if (not valid_duration(value)
                    or type(observed) not in (int, float) or observed != value):
                raise ValueError(f"invalid native {key} pair for sample {index}")
        times.append(sample["activation_to_visible_ms"])
    p95 = sorted(times)[math.ceil(.95 * SAMPLE_COUNT) - 1]
    if p95 >= P95_LIMIT_MS:
        raise ValueError(f"Discover activation p95 {p95:.3f} ms is not below {P95_LIMIT_MS} ms")
    if doc.get("meets_500ms_p95_goal") is not True:
        raise ValueError("Discover receipt did not record the native timing goal as met")
    return p95


def self_test():
    import copy

    sha, binary, tree, pr_head = "a" * 40, "b" * 64, "c" * 40, "d" * 40
    identity = (sha, binary, tree, pr_head)
    samples = [{"sample": i, "activation_to_visible_ms": 350 + i, "selection_to_move_ms": 39.5}
               for i in range(1, SAMPLE_COUNT + 1)]
    good = {
        "schema_version": 2, "commit": sha, "checkout_tree": tree, "pr_head": pr_head,
        "executable_sha256": binary, "runner": "Windows",
        "fixture_controls": CONTROL_COUNT, "attempts_planned": SAMPLE_COUNT, "completed": SAMPLE_COUNT,
        "polling_interval_ms": 20, "click_count": 0, "samples": samples, "meets_500ms_p95_goal": True,
        "attempts": [dict(row, oracle_stage="passed", overlay_after_move="none") for row in samples],
    }
    assert check_receipt(read_receipt(io.BytesIO(json.dumps(good).encode("utf-16"))), *identity) == 369
    try:
        read_receipt(io.BytesIO(b" " * (MAX_BYTES + 1)))
    except ValueError as exc:
        assert "exceeds its byte cap" in str(exc), str(exc)
    else:
        raise AssertionError("accepted an oversized Discover witness")
    for bad, expected in (
        (lambda d: d.update(executable_sha256="c" * 64), "bind"),
        (lambda d: d.update(commit=pr_head), "bind"),
        (lambda d: d.update(checkout_tree="e" * 40), "bind"),
        (lambda d: d.update(pr_head=sha), "bind"),
        (lambda d: d.pop("pr_head"), "bind"),
        (lambda d: d["attempts"][2].update(overlay_after_move="non-benchmark-overlay"), "left badges"),
        (lambda d: d["attempts"][2].update(overlay_after_move="original-badges"), "left badges"),
        (lambda d: d.update(runner="Linux"), "on Windows"),
        (lambda d: d.update(completed=5, samples=d["samples"][:5]), "5/20"),
        (lambda d: d.update(click_count=False), "click_count"),
        (lambda d: d.update(fixture_controls=49), "fixture_controls"),
        (lambda d: d["attempts"][2].update(oracle_stage="await-all-50-pixels"), "all badges"),
        (lambda d: d["attempts"][2].update(selection_to_move_ms=None), "selection_to_move_ms"),
        (lambda d: d["samples"][3].update(sample=3), "repeated"),
        (lambda d: d["samples"][3].update(activation_to_visible_ms=float("inf")), "activation_to_visible_ms"),
        (lambda d: [r.update(activation_to_visible_ms=500) for col in ("samples", "attempts")
                    for r in d[col][-2:]], "not below 500"),
    ):
        doc = copy.deepcopy(good)
        bad(doc)
        try:
            check_receipt(doc, *identity)
        except ValueError as exc:
            assert expected in str(exc), str(exc)
        else:
            raise AssertionError(f"accepted invalid receipt ({expected})")
    ready = {
        "schema_version": 2, "commit": sha, "checkout_tree": tree, "pr_head": pr_head,
        "executable_sha256": binary,
        "fixture_controls": 1, "oracle_stage": "passed", "click_count": 0,
        "activation_to_visible_ms": 287.66, "selection_to_move_ms": 44.14,
    }
    check_cold_readiness(read_receipt(io.BytesIO(json.dumps(ready).encode("utf-16"))), *identity)
    for changes in ({}, {"click_count": 1}, {"oracle_stage": "await-single-badge"},
                    {"selection_to_move_ms": None}, {"executable_sha256": "c" * 64},
                    {"fixture_controls": 50}):
        try:
            check_cold_readiness(ready | changes if changes else {}, *identity)
        except ValueError:
            pass
        else:
            raise AssertionError("accepted a missing, mismatched or failed cold readiness witness")
    # Main/push/build-only integration receipts have no PR parent.
    check_receipt(good | {"pr_head": None}, sha, binary, tree, None)
    try:
        check_receipt(good, sha, binary, tree, sha)
    except ValueError as exc:
        assert "expected" in str(exc), str(exc)
    else:
        raise AssertionError("accepted a PR head as its own integration checkout")
    print("Discover receipts: exact checkout/tree/PR parent and strict cold/warm gates verified")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("receipt", type=Path, nargs="?")
    parser.add_argument("--cold-readiness", type=Path)
    parser.add_argument("--expected-sha")
    parser.add_argument("--expected-binary")
    parser.add_argument("--expected-tree")
    parser.add_argument("--expected-pr-head")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return
    if not all((args.receipt, args.cold_readiness, args.expected_sha,
                args.expected_binary, args.expected_tree)):
        parser.error("receipt, --cold-readiness, --expected-sha, --expected-tree and --expected-binary are required")
    identity = (args.expected_sha, args.expected_binary, args.expected_tree, args.expected_pr_head)
    with args.cold_readiness.open("rb") as stream:
        check_cold_readiness(read_receipt(stream), *identity)
    with args.receipt.open("rb") as stream:
        p95 = check_receipt(read_receipt(stream), *identity)
    print(f"PASS: {SAMPLE_COUNT}/{SAMPLE_COUNT} all {CONTROL_COUNT} badges and verified moves; "
          f"no clicks; activation p95 {p95:.3f} ms < {P95_LIMIT_MS} ms")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as exc:
        print(f"DISCOVER-GATE-FAIL: {exc}", file=sys.stderr)
        sys.exit(1)
