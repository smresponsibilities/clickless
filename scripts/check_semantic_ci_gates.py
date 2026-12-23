#!/usr/bin/env python3
"""Fail closed if essential semantic CI jobs, native tests or artifacts disappear.

No PyYAML dependency: only checks the repository's tightly scoped CI layout.
Dynamic job results come from GitHub's needs JSON; this never substitutes
static source checks for executable native acceptance.
"""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import sys
import zipfile
import zlib

WORKFLOW = Path(".github/workflows/ci.yml")
BASE_JOBS = {
    "fmt", "preflight-core", "preflight-windows", "preflight-semantic",
    "build-test", "universal-macos", "security-audit", "certify-semantic-gates",
}
REQUIRED_STEPS = {
    "preflight-core": [
        "Verify 3-crate workspace boundary",
        "Run targeted semantic core tests",
        "Run core settings regressions",
        "Check required semantic CI gates",
    ],
    "preflight-windows": ["Windows semantic fixture syntax and message-pump preflight"],
    "preflight-semantic": [
        "Check native CLI and test targets before linking",
        "Early Windows semantic compile gate",
        "Run native semantic phase and settings lifecycle regressions",
        "Build Windows semantic fixture binary",
        "Windows semantic hook interaction oracle",
        "Native hung-provider containment and recovery",
        "Edge semantic hook interaction oracle",
        "Windows semantic build without fixture input",
        "Stage and launch production semantic binaries",
        "Retain Windows semantic interaction evidence",
    ],
    "build-test": [
        "Check clickless-platform without default features",
        "Clippy", "Test", "Ten fresh WinUI cold-start acceptance runs",
        "Retain cold-start regression evidence",
        "Enforce CPU grid raster frame budget",
        "Build feature-enabled Windows release archive and test extracted binaries",
        "Verify WinUI and GPUI settings through independent UI Automation",
        "Audit release PE dependencies and verify archive checksum",
        "Install and uninstall audited candidate via isolated Scoop",
        "Install and uninstall audited candidate via local WinGet manifest",
        "Retain semantic release candidate and acceptance evidence",
        "Build and package Windows portable archive",
        "Audit Windows portable ZIP imports",
        "Install portable Windows archive and capture desktop UI",
        "Build and package Linux archive",
        "Build macOS bundle",
        "Package macOS distribution archive & Homebrew verification",
        "Launch installed macOS app bundle in native WindowServer",
    ],
    "universal-macos": ["Assemble and verify universal release candidate"],
    "security-audit": ["Audit committed lockfile"],
    "certify-semantic-gates": [
        "Enforce all required CI job conclusions",
        "Verify semantic release ZIP and evidence",
    ],
}
PARITY_STEPS = [
    "Independent search-to-click native fixture",
    "Independent WPF nested-scroll native fixture",
]

def gate_errors(source: str, tier: str) -> list[str]:
    matches = list(re.finditer(r"(?m)^  ([a-z][\w-]+):\s*$", source))
    jobs = {
        match.group(1): source[match.end():matches[i + 1].start() if i + 1 < len(matches) else len(source)]
        for i, match in enumerate(matches)
    }
    errors = [f"missing job: {job}" for job in sorted(BASE_JOBS - jobs.keys())]
    for job, required in REQUIRED_STEPS.items():
        body = jobs.get(job, "")
        found = re.findall(r"(?m)^      - name: (.+?)\s*$", body)
        for step in required + (PARITY_STEPS if tier == "parity" and job == "preflight-semantic" else []):
            if found.count(step) != 1:
                errors.append(f"{job}: required step {step!r} count {found.count(step)}")
    matrix = jobs.get("build-test", "")
    preflight = jobs.get("preflight-semantic", "")
    if "--features semantic-hints,test-fixture-target" not in preflight:
        errors.append("missing native fixture feature gate")
    if "--features semantic-hints" not in matrix:
        errors.append("missing feature-enabled release build")
    for gate in ("semantic-release-archive.ps1", "semantic-settings-hosts.ps1",
                 "semantic-scoop-install.ps1", "semantic-winget-install.ps1"):
        if gate not in matrix:
            errors.append(f"missing release oracle: {gate}")
    if "windows-semantic-release-candidate" not in matrix:
        errors.append("missing semantic candidate artifact name")
    if "clickless-desktop-evidence" not in matrix:
        errors.append("missing main desktop capture evidence")
    if "--allow-unavailable-macos" in source:
        errors.append("macOS native desktop acceptance cannot tolerate unavailable GUI")
    if "needs:" not in jobs.get("certify-semantic-gates", ""):
        errors.append("missing certification dependency")
    if tier == "parity":
        for gate in ("-ParityOnly", "native_nested_scroll_changes_only_selected_region", "--ignored"):
            if gate not in preflight:
                errors.append(f"missing parity execution: {gate}")
    return errors

ARCHIVE = "Clickless-windows-x64-semantic-candidate.zip"
RECEIPTS = {
    "semantic-release-archive-result.json": (
        "archive_sha256", ("extracted_launch_passed", "extracted_files_removed"),
    ),
    "semantic-settings-hosts-result.json": (None, ()),
    "windows-dependencies.json": ("sha256", ()),
    "semantic-scoop-result.json": (
        "archive_sha256", ("installed", "installed_bytes_launch_passed", "uninstalled_and_shims_removed"),
    ),
    "semantic-winget-result.json": (
        "archive_sha256", ("installed", "installed_path_launch_passed",
                           "uninstalled_and_links_removed", "local_manifest_restored"),
    ),
}


def artifact_errors(read_bytes) -> tuple[list[str], str | None]:
    """Validate each available artifact even when an independent one failed."""
    errors = []

    def read(name):
        try:
            data = read_bytes(name)
        except OSError as exc:
            errors.append(f"{name}: unreadable or missing ({type(exc).__name__})")
            return None
        if not data:
            errors.append(f"{name}: empty")
            return None
        return data

    def decode(data):
        # Windows PowerShell 5.1 Set-Content defaults to UTF-16; pwsh uses UTF-8.
        return data.decode("utf-16") if data[:2] in (b"\xff\xfe", b"\xfe\xff") else data.decode("utf-8-sig")

    archive = read(ARCHIVE)
    checksum = read(ARCHIVE + ".sha256")
    actual = hashlib.sha256(archive).hexdigest() if archive is not None else None
    if checksum is not None:
        try:
            parts = decode(checksum).split()
        except UnicodeError:
            parts = []
        if not parts or not re.fullmatch(r"[0-9a-fA-F]{64}", parts[0]):
            errors.append(f"{ARCHIVE}.sha256: invalid SHA256 field")
        elif actual is not None and parts[0].lower() != actual:
            errors.append("semantic candidate SHA256 mismatch")
    if archive is not None:
        try:
            with zipfile.ZipFile(io.BytesIO(archive)) as z:
                if len(z.namelist()) != 6:
                    errors.append("semantic candidate ZIP member count is not six")
                if z.testzip() is not None:
                    errors.append("semantic candidate ZIP CRC failure")
        except (OSError, RuntimeError, zipfile.BadZipFile, zlib.error) as exc:
            errors.append(f"semantic candidate ZIP invalid ({type(exc).__name__})")

    for name, (hash_key, flags) in RECEIPTS.items():
        data = read(name)
        if data is None:
            continue
        try:
            receipt = json.loads(decode(data))
        except (UnicodeError, ValueError):
            errors.append(f"{name}: invalid JSON or encoding")
            continue
        if not isinstance(receipt, dict):
            errors.append(f"{name}: expected JSON object")
            continue
        if hash_key:
            claimed = receipt.get(hash_key)
            if not isinstance(claimed, str) or not re.fullmatch(r"[0-9a-fA-F]{64}", claimed):
                errors.append(f"{name}: invalid {hash_key}")
            elif actual is not None and claimed.lower() != actual:
                errors.append(f"{name}: {hash_key} does not match candidate ZIP")
        for flag in flags:
            if receipt.get(flag) is not True:
                errors.append(f"{name}: {flag} is not true")
        if name == "semantic-settings-hosts-result.json" and receipt.get("failures") != []:
            errors.append(f"{name}: failures is not an empty list")
        if name == "semantic-winget-result.json":
            for key in ("primary_error", "cleanup_error"):
                if key not in receipt or receipt[key] is not None:
                    errors.append(f"{name}: {key} is not null")
            if receipt.get("restoration_errors") != []:
                errors.append(f"{name}: restoration_errors is not an empty list")
    return errors, actual


def verify_artifact(root: Path) -> None:
    errors, actual = artifact_errors(lambda name: (root / name).read_bytes())
    if errors:
        raise ValueError("acceptance evidence failed:\n  - " + "\n  - ".join(errors))
    print(f"Semantic candidate ZIP and {len(RECEIPTS)} JSON evidence files verified SHA256 {actual}")


def test_artifact_verifier() -> None:
    archive = io.BytesIO()
    with zipfile.ZipFile(archive, "w") as z:
        for i in range(6):
            z.writestr(f"fixture-{i}", b"fixture")
    candidate = archive.getvalue()
    sha = hashlib.sha256(candidate).hexdigest()
    fixture = {ARCHIVE: candidate, ARCHIVE + ".sha256": sha.encode()}
    for name, (hash_key, flags) in RECEIPTS.items():
        receipt = dict.fromkeys(flags, True)
        if hash_key:
            receipt[hash_key] = sha
        receipt.update(failures=[], primary_error=None, cleanup_error=None, restoration_errors=[])
        fixture[name] = json.dumps(receipt).encode("utf-16" if hash_key is None else "utf-8")

    def read(name):
        if name not in fixture:
            raise FileNotFoundError(name)
        return fixture[name]

    assert artifact_errors(read) == ([], sha)
    fixture[ARCHIVE + ".sha256"] = b"0" * 64
    fixture["windows-dependencies.json"] = b"invalid json"
    fixture["semantic-release-archive-result.json"] = fixture["semantic-release-archive-result.json"].replace(
        sha.encode(), b"0" * 64,
    )
    del fixture["semantic-scoop-result.json"]
    winget = json.loads(fixture["semantic-winget-result.json"])
    winget["installed_path_launch_passed"] = False
    winget["primary_error"] = "shell launch failed"
    fixture["semantic-winget-result.json"] = json.dumps(winget).encode()
    errors, _ = artifact_errors(read)
    assert errors == [
        "semantic candidate SHA256 mismatch",
        "semantic-release-archive-result.json: archive_sha256 does not match candidate ZIP",
        "windows-dependencies.json: invalid JSON or encoding",
        "semantic-scoop-result.json: unreadable or missing (FileNotFoundError)",
        "semantic-winget-result.json: installed_path_launch_passed is not true",
        "semantic-winget-result.json: primary_error is not null",
    ], errors


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--tier", choices=("p0", "parity"), default="p0")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--check-results", action="store_true")
    parser.add_argument("--verify-artifact", type=Path)
    args = parser.parse_args()
    if args.check_results:
        needs = json.loads(os.environ.get("NEEDS_JSON", "{}"))
        expected = BASE_JOBS - {"certify-semantic-gates"}
        invalid = {job: needs.get(job, {}).get("result", "missing")
                   for job in expected if needs.get(job, {}).get("result") != "success"}
        if invalid:
            raise ValueError(f"required CI job was failed/skipped/cancelled: {invalid}")
        print(f"All {len(expected)} required CI job conclusions: success")
        return
    if args.verify_artifact:
        verify_artifact(args.verify_artifact)
        return
    source = WORKFLOW.read_text(encoding="utf-8")
    errors = gate_errors(source, args.tier)
    if errors:
        raise ValueError("; ".join(errors))
    if args.self_test:
        test_artifact_verifier()
        removed = source.replace("      - name: Windows semantic hook interaction oracle",
                                 "      - name: Removed semantic gate", 1)
        if not gate_errors(removed, args.tier):
            raise ValueError("negative fixture failed to catch removed mandatory gate")
        if args.tier == "parity":
            removed = source.replace("      - name: Independent WPF nested-scroll native fixture",
                                     "      - name: Removed WPF gate", 1)
            if not gate_errors(removed, args.tier):
                raise ValueError("negative fixture failed to catch removed parity gate")
    print(f"Semantic {args.tier} workflow gate inventory and self-tests passed")

if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError, json.JSONDecodeError, zipfile.BadZipFile) as exc:
        print(f"SEMANTIC-CI-GATE-FAIL: {exc}", file=sys.stderr)
        sys.exit(1)
