#!/usr/bin/env python3
"""Fail closed if essential semantic CI jobs, native tests or artifacts disappear.

No PyYAML dependency: only checks the repository's tightly scoped CI layout.
Dynamic job results come from GitHub's needs JSON; this never substitutes
static source checks for executable native acceptance.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import sys
import zipfile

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

def verify_artifact(root: Path) -> None:
    required = ["Clickless-windows-x64-semantic-candidate.zip",
                "Clickless-windows-x64-semantic-candidate.zip.sha256",
                "semantic-release-archive-result.json",
                "semantic-settings-hosts-result.json",
                "windows-dependencies.json",
                "semantic-scoop-result.json",
                "semantic-winget-result.json"]
    missing = [p for p in required if not (root / p).is_file() or (root / p).stat().st_size == 0]
    if missing:
        raise ValueError(f"missing/empty acceptance evidence: {missing}")
    archive = root / required[0]
    expected = (root / required[1]).read_text(encoding="utf-8-sig").split()[0].lower()
    actual = hashlib.sha256(archive.read_bytes()).hexdigest()
    if len(expected) != 64 or actual != expected:
        raise ValueError("semantic candidate SHA256 mismatch")
    with zipfile.ZipFile(archive) as z:
        if z.testzip() is not None:
            raise ValueError("semantic candidate ZIP CRC failure")
        if len(z.namelist()) != 6:
            raise ValueError("semantic candidate ZIP member count is not six")
    for p in required[2:]:
        raw = (root / p).read_bytes()
        # Windows PowerShell 5.1 Set-Content defaults to UTF-16; pwsh uses UTF-8.
        decoded = raw.decode("utf-16") if raw[:2] in (b"\xff\xfe", b"\xfe\xff") else raw.decode("utf-8-sig")
        json.loads(decoded)
    print(f"Semantic candidate ZIP and {len(required)-2} JSON evidence files verified SHA256 {actual}")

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
        removed = source.replace("      - name: Windows semantic hook interaction oracle",
                                 "      - name: Removed semantic gate", 1)
        if not gate_errors(removed, args.tier):
            raise ValueError("negative fixture failed to catch removed mandatory gate")
        if args.tier == "parity":
            removed = source.replace("      - name: Independent WPF nested-scroll native fixture",
                                     "      - name: Removed WPF gate", 1)
            if not gate_errors(removed, args.tier):
                raise ValueError("negative fixture failed to catch removed parity gate")
    print(f"Semantic {args.tier} workflow gate inventory and deletion self-test passed")

if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError, json.JSONDecodeError, zipfile.BadZipFile) as exc:
        print(f"SEMANTIC-CI-GATE-FAIL: {exc}", file=sys.stderr)
        sys.exit(1)
