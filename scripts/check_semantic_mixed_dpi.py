#!/usr/bin/env python3
"""Fail-closed reader for the opt-in native mixed-DPI acceptance receipt."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import sys

MAX_BYTES = 16 * 1024
BOOL_CHECKS = (
    "same_window_after_dpi_change",
    "stale_badge_no_output",
    "focus_loss_no_output",
    "zero_mouse_button_output",
)
HEX40 = re.compile(r"[0-9a-f]{40}\Z")
HEX64 = re.compile(r"[0-9a-f]{64}\Z")


def strict_object(pairs: list[tuple[str, object]]) -> dict[str, object]:
    values: dict[str, object] = {}
    for key, value in pairs:
        if key in values:
            raise ValueError("duplicate receipt field")
        values[key] = value
    return values


def bounded_receipt(stream) -> dict[str, object]:
    raw = stream.read(MAX_BYTES + 1)
    if len(raw) > MAX_BYTES:
        raise ValueError("mixed-DPI receipt exceeds its byte cap")
    # Windows PowerShell 5.1 can write UTF-16 with a BOM; the default
    # pipeline codepage is safe for this all-ASCII schema as well.
    encoding = "utf-16" if raw.startswith((b"\xff\xfe", b"\xfe\xff")) else "utf-8-sig"
    result = json.loads(raw.decode(encoding), object_pairs_hook=strict_object)
    if not isinstance(result, dict):
        raise ValueError("mixed-DPI receipt is not an object")
    return result


def check_identity(doc: dict[str, object], expected_sha: str, expected_binary: str) -> None:
    if HEX40.fullmatch(expected_sha) is None or HEX64.fullmatch(expected_binary) is None:
        raise ValueError("expected checkout and executable hashes must be lowercase hex")
    if type(doc.get("schema_version")) is not int or doc["schema_version"] != 1:
        raise ValueError("unrecognized mixed-DPI receipt schema")
    if doc.get("commit") != expected_sha or doc.get("executable_sha256") != expected_binary:
        raise ValueError("mixed-DPI receipt is not bound to the supplied checkout and executable")


def check_prerequisite_absence(doc: dict[str, object], expected_sha: str, expected_binary: str) -> str:
    check_identity(doc, expected_sha, expected_binary)
    if doc.get("outcome") != "not-run" or doc.get("stage") != "mixed-dpi-prerequisite":
        raise ValueError("not-run receipt must stop at the mixed-DPI prerequisite")
    reason = doc.get("prerequisite_reason")
    if reason not in ("fewer-than-two-usable-monitors", "no-distinct-monitor-dpi-pair"):
        raise ValueError("unrecognized mixed-DPI prerequisite reason")
    moves = doc.get("fresh_exact_move_count")
    if doc.get("measured_dpi") != [] or type(moves) is not int or moves != 0:
        raise ValueError("not-run receipt unexpectedly contains DPI or movement proof")
    if any(doc.get(key) is not False for key in BOOL_CHECKS):
        raise ValueError("not-run receipt unexpectedly claims native coverage")
    return reason


def check_receipt(doc: dict[str, object], expected_sha: str, expected_binary: str) -> tuple[int, int]:
    check_identity(doc, expected_sha, expected_binary)
    if doc.get("outcome") != "pass" or doc.get("stage") != "done":
        raise ValueError("mixed-DPI native fixture did not pass to completion")
    dpi = doc.get("measured_dpi")
    if (
        not isinstance(dpi, list)
        or len(dpi) != 2
        or any(type(value) is not int or not 1 <= value <= 768 for value in dpi)
        or dpi[0] == dpi[1]
    ):
        raise ValueError("receipt does not prove two distinct valid DPI measurements")
    moves = doc.get("fresh_exact_move_count")
    if type(moves) is not int or moves != 2:
        raise ValueError("need one independent exact move on each display")
    if any(doc.get(key) is not True for key in BOOL_CHECKS):
        raise ValueError("missing same-window, stale-badge, focus-loss or zero-button proof")
    return dpi[0], dpi[1]


def self_test() -> None:
    import io

    sha, binary = "a" * 40, "1" * 64
    good = {
        "schema_version": 1,
        "commit": sha,
        "executable_sha256": binary,
        "outcome": "pass",
        "stage": "done",
        "measured_dpi": [96, 144],
        "fresh_exact_move_count": 2,
        **dict.fromkeys(BOOL_CHECKS, True),
    }
    for encoding in ("utf-8", "utf-16"):
        assert check_receipt(bounded_receipt(io.BytesIO(json.dumps(good).encode(encoding))), sha, binary) == (96, 144)
    bad = [
        {"schema_version": True},
        {"commit": "b" * 40},
        {"executable_sha256": "c" * 64},
        {"outcome": "not-run"},
        {"stage": "foreground-loss"},
        {"measured_dpi": [96, 96]},
        {"measured_dpi": [96, True]},
        {"measured_dpi": [0, 144]},
        {"fresh_exact_move_count": 1},
        *({key: False} for key in BOOL_CHECKS),
        {"zero_mouse_button_output": 1},
    ]
    for mutation in bad:
        try:
            check_receipt(good | mutation, sha, binary)
        except ValueError:
            continue
        raise AssertionError(f"accepted invalid receipt field: {next(iter(mutation))}")
    for raw in (b'{"outcome":"fail","outcome":"pass"}', b" " * (MAX_BYTES + 1), b"[]"):
        try:
            bounded_receipt(io.BytesIO(raw))
        except ValueError:
            continue
        raise AssertionError("accepted invalid receipt encoding or shape")
    absent = good | {
        "outcome": "not-run",
        "stage": "mixed-dpi-prerequisite",
        "prerequisite_reason": "fewer-than-two-usable-monitors",
        "measured_dpi": [],
        "fresh_exact_move_count": 0,
        **dict.fromkeys(BOOL_CHECKS, False),
    }
    assert check_prerequisite_absence(absent, sha, binary) == "fewer-than-two-usable-monitors"
    assert check_prerequisite_absence(absent | {"prerequisite_reason": "no-distinct-monitor-dpi-pair"}, sha, binary) == "no-distinct-monitor-dpi-pair"
    absence_failures = [
        {"observed_window": "untrusted", "prerequisite_reason": "not-proven"},
        {"measured_dpi": [96, 144]},
        {"fresh_exact_move_count": False},
        {"fresh_exact_move_count": 1},
        {"same_window_after_dpi_change": True},
        {"commit": "b" * 40},
        {"executable_sha256": "a" * 64},
        {"outcome": "failed"},
    ]
    for mutation in absence_failures:
        try:
            check_prerequisite_absence(absent | mutation, sha, binary)
        except ValueError:
            continue
        raise AssertionError("accepted forged native coverage or prerequisite absence")
    try:
        check_receipt(absent, sha, binary)
    except ValueError:
        pass
    else:
        raise AssertionError("prerequisite absence certified a native pass")
    print(f"{2 + len(bad) + 3 + 3 + len(absence_failures)} mixed-DPI receipt controls passed")


def main() -> int:
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("receipt", type=Path, nargs="?")
    cli.add_argument("--expected-sha")
    cli.add_argument("--expected-binary")
    cli.add_argument("--self-test", action="store_true")
    cli.add_argument("--allow-observed-prerequisite-absence", action="store_true",
                     help="validate a dedicated CI observation as NOT RUN, not as acceptance")
    args = cli.parse_args()
    if args.self_test:
        self_test()
        return 0
    if args.receipt is None or not args.expected_sha or not args.expected_binary:
        cli.error("a receipt, --expected-sha and --expected-binary are required")
    try:
        with args.receipt.open("rb") as file:
            doc = bounded_receipt(file)
        if args.allow_observed_prerequisite_absence and doc.get("outcome") == "not-run":
            reason = check_prerequisite_absence(doc, args.expected_sha, args.expected_binary)
            print(f"NOT RUN: mixed-DPI prerequisite unavailable ({reason})")
            return 0
        dpi = check_receipt(doc, args.expected_sha, args.expected_binary)
    except (OSError, ValueError) as error:
        print(f"FAIL: {error}", file=sys.stderr)
        return 1
    print(f"PASS: verified mixed-DPI receipt ({dpi[0]}/{dpi[1]} DPI)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
