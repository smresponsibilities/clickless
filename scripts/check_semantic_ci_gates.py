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
import struct
import sys
import zipfile
import zlib

WORKFLOW = Path(".github/workflows/ci.yml")
BASE_JOBS = {
    "fmt", "preflight-core", "preflight-windows", "preflight-semantic",
    "build-test", "universal-macos", "security-audit", "certify-semantic-gates", "preflight-discover",
}
REQUIRED_STEPS = {
    "preflight-core": [
        "Verify 3-crate workspace boundary",
        "Run targeted semantic core tests",
        "Run core settings regressions",
        "Check required semantic CI gates",
        "Exercise the native Discover receipt contract",
    ],
    "preflight-windows": ["Windows semantic fixture syntax and message-pump preflight"],
    "preflight-semantic": [
        "Check native CLI and test targets before linking",
        "Early Windows semantic compile gate",
        "Lint native CLI and test targets before linking",
        "Run native semantic phase and settings lifecycle regressions",
        "Build Windows semantic fixture binary",
        "Windows semantic hook interaction oracle",
        "Native hung-provider containment and recovery",
        "Edge semantic hook interaction oracle",
        "Windows semantic build without fixture input",
        "Stage and launch production semantic binaries",
        "Retain Windows semantic interaction evidence",
    ],
    "preflight-discover": [
        "Build optimized Discover fixture",
        "Run native Discover and enforce the exact timing receipt",
        "Retain complete or first-failure Discover evidence",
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
        "Verify Windows installer receipts before artifact publication",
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
COMBINED_SCROLL_STEP = "One-activation WPF Search Follow scoped-scroll journey"

PARITY_STEPS = [
    "Independent search-to-click native fixture",
    "Independent direct Search and Hints activation fixture",
    "Independent same-window click follow-through fixture",
    "Independent native double-click and stale-second-tap fixture",
    "Independent WPF nested-scroll native fixture",
    COMBINED_SCROLL_STEP,
]

# The diagnostic escape is intentionally narrower than a release gate.
# These isolated binaries produce evidence only; any native step failure
# still leaves preflight-semantic failed for certification.
PRODUCTION_DIAGNOSTIC_STEPS = (
    "Windows semantic build without fixture input",
    "Stage and launch production semantic binaries",
)
PRODUCTION_DIAGNOSTIC_SCOPE = """
!cancelled() && steps.semantic_cli_check.outcome == 'success' &&
steps.semantic_platform_check.outcome == 'success' &&
(success() || (github.repository == 'smresponsibilities/clickless' &&
github.event_name == 'pull_request' && github.event.pull_request.draft == true &&
github.event.pull_request.head.repo.full_name == github.repository &&
((github.event.pull_request.number == 22 && github.event.pull_request.head.ref == 'feat/semantic-homerow-parity') ||
 (github.event.pull_request.number == 43 && github.event.pull_request.head.ref == 'feat/semantic-word-navigation'))))
"""


def production_diagnostic_errors(source: str) -> list[str]:
    errors = []
    expected = "".join(PRODUCTION_DIAGNOSTIC_SCOPE.split())
    for name in PRODUCTION_DIAGNOSTIC_STEPS:
        match = re.search(
            rf"(?ms)^      - name: {re.escape(name)}\n(.*?)(?=^      - |\Z)", source
        )
        condition = re.search(r"(?s)\$\{\{(.+?)}}", match[1]) if match else None
        if not condition or "".join(condition[1].split()) != expected:
            errors.append(f"unsafe or unavailable production diagnostic scope: {name!r}")
    return errors


def fixture_isolation_errors(source: str) -> list[str]:
    steps = dict(re.findall(r"(?ms)^      - name: ([^\n]+)\n(.*?)(?=^      - |\Z)", source))
    staged = r"$env:RUNNER_TEMP\semantic-fixture-bin\clickless.exe"
    fixture_build = steps.get("Build Windows semantic fixture binary", "")
    errors = []
    if not all(x in fixture_build for x in (
        "semantic-fixture-bin", "Copy-Item", "Get-FileHash", "sha256=$sha", "$env:GITHUB_OUTPUT",
    )):
        errors.append("missing independently hashed Windows fixture executable")
    for name in (
        "Windows semantic hook interaction oracle",
        "Independent search-to-click native fixture",
        "Independent direct Search and Hints activation fixture",
        "Independent same-window click follow-through fixture",
        "Independent native double-click and stale-second-tap fixture",
        "Independent native Control-click and modifier-release fixture",
        "Independent WPF nested-scroll native fixture",
        COMBINED_SCROLL_STEP,
        "Edge semantic hook interaction oracle",
        "Packaged Windows saved-label relaunch and edit",
        "Observe genuine Windows mixed-DPI topology",
    ):
        body = steps.get(name, "")
        if staged not in body or r"$env:GITHUB_WORKSPACE\target\debug\clickless.exe" in body:
            errors.append(f"Windows oracle can launch mutable Cargo output: {name!r}")
        if name == "Independent native double-click and stale-second-tap fixture" and (
            "-DoubleClickOnly -ExpectedSha (git rev-parse HEAD)" not in body
            or "steps.semantic_fixture_build.outputs.sha256" not in body
            or "continue-on-error:" in body
        ):
            errors.append("missing strict, hash-bound native double-click fixture")
        if name == "Independent native Control-click and modifier-release fixture" and (
            "-ControlClickOnly -ExpectedSha (git rev-parse HEAD)" not in body
            or "steps.semantic_fixture_build.outputs.sha256" not in body
            or "continue-on-error:" in body
        ):
            errors.append("missing strict, hash-bound native Control-click fixture")
        if name in (
            "Packaged Windows saved-label relaunch and edit",
            "Observe genuine Windows mixed-DPI topology",
        ) and ("steps.semantic_fixture_build.outputs.sha256" not in body
               or "$sha256 -cne $env:CLICKLESS_FIXTURE_SHA256" not in body):
            errors.append(f"missing audited Windows fixture identity: {name!r}")
    combined = steps.get(COMBINED_SCROLL_STEP, "")
    if (any(token not in combined for token in (
        "steps.semantic_fixture_build.outputs.sha256",
        "semantic-scroll-chain.ps1",
        "-FromSearchFollow -ExpectedSha (git rev-parse HEAD)",
    )) or "continue-on-error:" in combined):
        errors.append("combined scroll must run the exact verified Windows fixture without overruling failures")
    return errors


DRAFT_JOB_SCOPE = (
    "github.repository == 'smresponsibilities/clickless' && github.event_name == 'pull_request' "
    "&& github.event.pull_request.number == 43 && github.event.pull_request.draft == true "
    "&& github.event.pull_request.head.repo.full_name == github.repository "
    "&& github.head_ref == 'feat/semantic-word-navigation'"
)
DRAFT_JOB_GROUPS = {
    "preflight-semantic": ("'clickless-ci-draft-43-native-win'", "format('ci-native-{0}', github.run_id)"),
    "preflight-discover": ("'clickless-ci-draft-43-native-discover'", "format('ci-discover-{0}', github.run_id)"),
    "build-test": ("format('clickless-ci-draft-43-platform-{0}', matrix.os)",
                   "format('ci-matrix-{0}-{1}', github.run_id, matrix.os)"),
    "universal-macos": ("'clickless-ci-draft-43-universal-mac'", "format('ci-universal-mac-{0}', github.run_id)"),
}


def draft_job_queue_errors(source: str, jobs: dict[str, str]) -> list[str]:
    errors = []
    group = re.search(r"(?m)^  group: ([^\n]+)$", source)
    if not group or f"|| ({DRAFT_JOB_SCOPE})) && github.run_id" not in group[1]:
        errors.append("owner draft #43 Windows work can block on another run's macOS or unrelated jobs")
    for job, (scoped, fallback) in DRAFT_JOB_GROUPS.items():
        match = re.search(r"(?m)^    concurrency:\n      group: ([^\n]+)\n      cancel-in-progress: false$",
                          jobs.get(job, ""))
        expected = "${{ (" + DRAFT_JOB_SCOPE + ") && " + scoped + " || " + fallback + " }}"
        if not match or match[1] != expected:
            errors.append(f"unsafe or missing independent active job queue: {job}")
    return errors



def universal_mac_errors(matrix: str, universal: str) -> list[str]:
    errors = []
    header = universal.split("    steps:", 1)[0]
    success = "!cancelled() && needs.fmt.result == 'success' && needs.build-test.result == 'success'"
    if (f"    if: ${{{{ {success} }}}}" not in header
            or "    needs: [fmt, build-test]" not in header):
        errors.append("universal macOS must not run without a successful native matrix")
    runner_matrix = re.search(r"(?m)^        os: \[([^\n]+)\]$", matrix)
    platforms = [label.strip() for label in runner_matrix[1].split(",")] if runner_matrix else []
    if (len(platforms) != 4 or set(platforms) != {
            "ubuntu-24.04", "windows-latest", "macos-15", "macos-15-intel",
    } or '    runs-on: ${{ matrix.os }}\n' not in matrix):
        errors.append("native matrix must keep the pinned macOS 15 Arm64 and Intel jobs")
    native_contract = (
        "lipo", "-verify_arch",
        "check_native_macos_bundle.py record", 'name: clickless-macos-native-${{ runner.arch }}',
        "target/release/Clickless-macos.zip.sha256", "target/release/native-proof.json",
    )
    assemble_contract = (
        "pattern: clickless-macos-native-*", "for arch in ARM64 X64", "ditto -x -k",
        "check_native_macos_bundle.py verify", '"$GITHUB_SHA"', "lipo -create", "codesign --verify --deep --strict",
    )
    if any(needle not in matrix for needle in native_contract):
        errors.append("native matrix must retain both architectures and actual archive checksum/provenance")
    if any(needle not in universal for needle in assemble_contract):
        errors.append("universal macOS must consume both exact-run native artifacts")
    return errors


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
    matrix_steps = re.findall(r"(?m)^      - name: (.+?)\s*$", matrix)
    release_order = (
        "Build feature-enabled Windows release archive and test extracted binaries",
        "Verify WinUI and GPUI settings through independent UI Automation",
        "Audit release PE dependencies and verify archive checksum",
        "Install and uninstall audited candidate via isolated Scoop",
        "Install and uninstall audited candidate via local WinGet manifest",
        "Verify Windows installer receipts before artifact publication",
        "Retain semantic release candidate and acceptance evidence",
        "Test",
    )
    if any(name not in matrix_steps for name in release_order) or sorted(
        release_order, key=matrix_steps.index
    ) != list(release_order):
        errors.append("complete installer receipts must be collected before the independent workspace test")
    if "clickless-desktop-evidence" not in matrix:
        errors.append("missing main desktop capture evidence")
    if "--allow-unavailable-macos" in source:
        errors.append("macOS native desktop acceptance cannot tolerate unavailable GUI")
    certification = jobs.get("certify-semantic-gates", "")
    if "needs:" not in certification or "preflight-discover" not in certification.split("steps:", 1)[0]:
        errors.append("missing certification dependency on the native Discover timing job")
    native_discover = jobs.get("preflight-discover", "")
    if any(item not in native_discover for item in (
        "runs-on: windows-latest", "cargo build --release --locked", "Get-FileHash",
        "semantic-discover-bin", "steps.discover_fixture.outputs.sha256",
        "-DiscoverOnly -ExpectedSha", "check_semantic_discover_benchmark.py",
        "'--expected-binary', $hash", "--cold-readiness", "windows-semantic-discover",
        "'--expected-sha'", "'--expected-tree', $tree",
        "github.event.pull_request.head.sha", "-ExpectedPrHead", "--expected-pr-head",
    )) or "continue-on-error:" in native_discover:
        errors.append("native Discover must build, launch and gate the exact optimized Windows fixture")
    if '--expected-source "$GITHUB_SHA"' not in certification:
        errors.append("candidate verifier must consume the exact workflow checkout SHA")
    cancel_line = re.search(r"(?m)^  cancel-in-progress: (.*)$", source)
    draft_queue = (
        "!(github.repository == 'smresponsibilities/clickless' && github.event_name == 'pull_request' "
        "&& github.event.pull_request.number == 43 && github.event.pull_request.head.repo.full_name "
        "== github.repository && github.head_ref == 'feat/semantic-word-navigation')"
    )
    if tier == "parity" and (not cancel_line or draft_queue not in cancel_line[1]):
        errors.append("draft #43 must queue without canceling useful native acceptance evidence")
    verifier = re.search(r"(?ms)^      - name: Verify Windows installer receipts before artifact publication\n"
                         r"(.*?)(?=^      - |\Z)", matrix)
    if (not verifier or '--expected-source "$env:GITHUB_SHA"' not in verifier[1]
            or "throw 'Exact checkout Windows installer evidence is incomplete'" not in verifier[1]):
        errors.append("Windows installer receipts need independent exact-checkout verification before upload")
    if tier == "parity":
        errors.extend(universal_mac_errors(matrix, jobs.get("universal-macos", "")))
        errors.extend(draft_job_queue_errors(source, jobs))
        errors.extend(production_diagnostic_errors(preflight))
        errors.extend(fixture_isolation_errors(preflight))
        for gate in ("-ParityOnly", "native_nested_scroll_changes_only_selected_region", "--ignored"):
            if gate not in preflight:
                errors.append(f"missing parity execution: {gate}")
    return errors

ARCHIVE = "Clickless-windows-x64-semantic-candidate.zip"
ARCHIVE_MEMBERS = {
    "clickless.exe", "clicklessctl.exe", "clickless-settings.exe",
    "README.md", "LICENSE-MIT", "LICENSE-APACHE",
}
INSTALLED_LAUNCH_RECEIPTS = (
    "production-launch-result.json",
    "scoop-launch/production-launch-result.json",
    "winget-launch/production-launch-result.json",
)
LAUNCH_MODES = ("off", "F8", "F9", "off")
RECEIPTS = {
    "semantic-release-archive-result.json": (
        "archive_sha256", ("extracted_launch_passed", "extracted_files_removed"),
    ),
    "semantic-settings-hosts-result.json": (None, ()),
    "windows-dependencies.json": ("sha256", ()),
    "semantic-scoop-result.json": (
        "archive_sha256", ("installed", "installed_bytes_launch_passed", "uninstalled_and_shims_removed"),
    ),
    "semantic-winget-installed-identity.json": ("archive_sha256", ()),
    "semantic-winget-result.json": (
        "archive_sha256", ("installed", "installed_path_launch_passed",
                           "uninstalled_and_links_removed", "local_manifest_restored"),
    ),
    **dict.fromkeys(INSTALLED_LAUNCH_RECEIPTS, (None, ("direct_installed_path", "staged_binaries_removed"))),
}


SETTINGS_HOSTS = ("WinUI", "GPUI")
SETTINGS_STEPS = (("Off", "F8"), ("F8", "F9"), ("F9", "Off"), ("Off", "Off"))
HASH64 = re.compile(r"[0-9a-fA-F]{64}\Z")
SOURCE_SHA = re.compile(r"[0-9a-f]{40}\Z")


def unique_fields(pairs):
    fields = {}
    for key, value in pairs:
        if key in fields:
            raise ValueError("duplicate JSON field")
        fields[key] = value
    return fields


def screenshot_error(data, receipt):
    digest = receipt.get("sha256")
    if (len(data) < 33 or data[:16] != b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"
            or not isinstance(digest, str) or hashlib.sha256(data).hexdigest() != digest.lower()):
        return "screenshot bytes or SHA256 do not match the captured PNG"
    width, height = struct.unpack(">II", data[16:24])
    if (width != receipt.get("width") or height != receipt.get("height")
            or width < 200 or height < 150 or width * height > 33554432
            or type(receipt.get("pid")) is not int or receipt["pid"] <= 0):
        return "screenshot has invalid geometry or owner receipt"
    return None


def settings_errors(receipt, read) -> list[str]:
    if receipt.get("failures") != []:
        return ["failures is not an empty list"]
    cases = receipt.get("cases")
    if not isinstance(cases, list) or len(cases) != len(SETTINGS_HOSTS) * len(SETTINGS_STEPS):
        return ["need all eight native WinUI/GPUI settings trials"]
    errors = []
    expected = [(host, trial, old, new) for host in SETTINGS_HOSTS
                for trial, (old, new) in enumerate(SETTINGS_STEPS, 1)]
    for row, (host, trial, old, new) in zip(cases, expected):
        key = f"{host} trial {trial}"
        if (not isinstance(row, dict)
                or (row.get("host"), row.get("previous"), row.get("next")) != (host, old, new)):
            errors.append(f"{key}: native transition missing or out of order")
            continue
        if any(row.get(flag) is not True for flag in ("readback", "persisted", "config_valid", "clean_close")):
            errors.append(f"{key}: missing readback, persisted config, validity or clean close")
        if row.get("save_invoked") is not (old != new):
            errors.append(f"{key}: wrong Save evidence")
        digest = row.get("config_sha256")
        if not isinstance(digest, str) or HASH64.fullmatch(digest) is None:
            errors.append(f"{key}: invalid persisted config SHA256")
        pids = []
        for phase in ("before", "after"):
            frame = row.get(f"{phase}_screenshot")
            name = f"{host}-{trial}-{phase}.png"
            if not isinstance(frame, dict) or frame.get("file") != name:
                errors.append(f"{key}: missing expected {phase} screenshot")
                continue
            pic = read(name)
            if pic is not None:
                error = screenshot_error(pic, frame)
                if error:
                    errors.append(f"{key}: {name}: {error}")
                else:
                    pids.append(frame["pid"])
        if len(pids) == 2 and pids[0] != pids[1]:
            errors.append(f"{key}: screenshot owner changed mid-trial")
    return errors


def direct_launch_errors(receipt, read, name) -> list[str]:
    """Check the child process witness, not just the installer's success flags."""
    launches = receipt.get("launches")
    if not isinstance(launches, list) or len(launches) != len(LAUNCH_MODES):
        return ["need an observed installed launch in off, F8, F9 and final off"]
    errors = []
    for trial, (launch, mode) in enumerate(zip(launches, LAUNCH_MODES), 1):
        label = f"launch {trial} ({mode})"
        if not isinstance(launch, dict) or launch.get("mode") != mode:
            errors.append(f"{label}: wrong installed launch sequence")
            continue
        if any(launch.get(flag) is not True for flag in (
            "image_identity_verified", "injected_activation_rejected", "daemon_exited",
        )):
            errors.append(f"{label}: exact image, input rejection or daemon exit was not proved")
        for flag in ("worker_observed", "observed_worker_exited"):
            if launch.get(flag) is not (mode != "off"):
                errors.append(f"{label}: wrong {flag} evidence")
        clicks = launch.get("click_count")
        samples = launch.get("rejection_samples")
        if type(clicks) is not int or clicks != 0 or type(samples) is not int or samples < 2:
            errors.append(f"{label}: no sampled zero-click evidence for both injected keys")
        frame = launch.get("settings_screenshot")
        if mode != "F8":
            if frame is not None:
                errors.append(f"{label}: unexpected installed Settings capture")
            continue
        screenshot = "installed-settings-F8.png"
        if not isinstance(frame, dict) or frame.get("file") != screenshot:
            errors.append(f"{label}: missing direct installed Settings capture")
            continue
        path = str(Path(name).with_name(screenshot).as_posix())
        picture = read(path)
        if picture is not None:
            error = screenshot_error(picture, frame)
            if error:
                errors.append(f"{label}: {error}")
    return errors


def installed_identity_errors(receipt, members) -> list[str]:
    rows = receipt.get("members")
    if not isinstance(rows, list):
        return ["missing observed installed bytes"]
    seen = set()
    errors = []
    for row in rows:
        key = row.get("member") if isinstance(row, dict) else None
        if not isinstance(key, str) or key not in ARCHIVE_MEMBERS or key in seen:
            errors.append("unexpected or duplicate installed member")
            continue
        seen.add(key)
        if row.get("matched") is not True or row.get("issues") != []:
            errors.append(f"{key}: installed-member oracle did not verify")
        for label in ("expected", "installed"):
            size, digest = row.get(f"{label}_bytes"), row.get(f"{label}_sha256")
            if (type(size) is not int or size <= 0 or not isinstance(digest, str)
                    or HASH64.fullmatch(digest) is None
                    or (key in members and (size, digest.lower()) != members[key])):
                errors.append(f"{key}: {label} identity does not match ZIP member bytes")
    errors.extend(f"missing installed member {key}" for key in sorted(ARCHIVE_MEMBERS - seen))
    return errors


def artifact_errors(read_bytes, expected_source: str) -> tuple[list[str], str | None]:
    """Validate each available artifact even when an independent one failed."""
    if SOURCE_SHA.fullmatch(expected_source) is None:
        raise ValueError("expected checkout source must be a lowercase 40-digit SHA")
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
    members = {}
    if archive is not None:
        try:
            with zipfile.ZipFile(io.BytesIO(archive)) as z:
                names = z.namelist()
                if len(names) != len(ARCHIVE_MEMBERS) or set(names) != ARCHIVE_MEMBERS:
                    errors.append("semantic candidate ZIP does not have the six distinct expected root members")
                else:
                    # Reading each member to EOF checks CRC as well as content identity.
                    for info in z.infolist():
                        try:
                            with z.open(info) as stream:
                                digest = hashlib.sha256()
                                for chunk in iter(lambda: stream.read(1024 * 1024), b""):
                                    digest.update(chunk)
                            members[info.filename] = (info.file_size, digest.hexdigest())
                        except (OSError, RuntimeError, zipfile.BadZipFile, zlib.error) as exc:
                            errors.append(f"semantic candidate ZIP unreadable member {info.filename} ({type(exc).__name__})")
        except (OSError, RuntimeError, zipfile.BadZipFile, zlib.error) as exc:
            errors.append(f"semantic candidate ZIP invalid ({type(exc).__name__})")

    for name, (hash_key, flags) in RECEIPTS.items():
        data = read(name)
        if data is None:
            continue
        try:
            receipt = json.loads(decode(data), object_pairs_hook=unique_fields)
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
        if name == "semantic-release-archive-result.json":
            if receipt.get("source_sha") != expected_source:
                errors.append(f"{name}: source_sha does not match the workflow checkout")
            rows = receipt.get("members")
            found = set()
            if not isinstance(rows, list):
                errors.append(f"{name}: missing member records")
            else:
                for row in rows:
                    key = row.get("name") if isinstance(row, dict) else None
                    if not isinstance(key, str) or key not in ARCHIVE_MEMBERS or key in found:
                        errors.append(f"{name}: unexpected or duplicate member record")
                        continue
                    found.add(key)
                    size, digest = row.get("bytes"), row.get("sha256")
                    if (type(size) is not int or size <= 0 or not isinstance(digest, str)
                            or not re.fullmatch(r"[0-9a-fA-F]{64}", digest)):
                        errors.append(f"{name}: invalid byte count or digest for {key}")
                    elif key in members and (size, digest.lower()) != members[key]:
                        errors.append(f"{name}: {key} does not match ZIP member bytes")
                for key in sorted(ARCHIVE_MEMBERS - found):
                    errors.append(f"{name}: missing member record {key}")
        if name == "semantic-settings-hosts-result.json":
            errors.extend(f"{name}: {error}" for error in settings_errors(receipt, read))
        if name == "semantic-winget-installed-identity.json":
            errors.extend(f"{name}: {error}" for error in installed_identity_errors(receipt, members))
        if name in INSTALLED_LAUNCH_RECEIPTS:
            errors.extend(f"{name}: {error}" for error in direct_launch_errors(receipt, read, name))
        if name == "semantic-winget-result.json":
            for key in ("primary_error", "cleanup_error"):
                if key not in receipt or receipt[key] is not None:
                    errors.append(f"{name}: {key} is not null")
            if receipt.get("restoration_errors") != []:
                errors.append(f"{name}: restoration_errors is not an empty list")
    return errors, actual


def verify_artifact(root: Path, expected_source: str) -> None:
    errors, actual = artifact_errors(lambda name: (root / name).read_bytes(), expected_source)
    if errors:
        raise ValueError("acceptance evidence failed:\n  - " + "\n  - ".join(errors))
    print(f"Semantic candidate ZIP for {expected_source} and {len(RECEIPTS)} JSON evidence files verified SHA256 {actual}")


def test_artifact_verifier() -> None:
    archive = io.BytesIO()
    with zipfile.ZipFile(archive, "w") as z:
        for key in sorted(ARCHIVE_MEMBERS):
            z.writestr(key, key.encode())
    candidate = archive.getvalue()
    sha = hashlib.sha256(candidate).hexdigest()
    source = "4" * 40
    fixture = {ARCHIVE: candidate, ARCHIVE + ".sha256": sha.encode()}
    for name, (hash_key, flags) in RECEIPTS.items():
        receipt = dict.fromkeys(flags, True)
        if hash_key:
            receipt[hash_key] = sha
        if name == "semantic-release-archive-result.json":
            receipt["members"] = [
                {"name": k, "bytes": len(k), "sha256": hashlib.sha256(k.encode()).hexdigest().upper()}
                for k in sorted(ARCHIVE_MEMBERS)
            ]
            receipt["source_sha"] = source
        if name == "semantic-settings-hosts-result.json":
            # Tiny byte/header fixtures exercise association, not PNG rendering.
            receipt["cases"] = []
            for host in SETTINGS_HOSTS:
                for trial, (old, new) in enumerate(SETTINGS_STEPS, 1):
                    case = dict(host=host, previous=old, next=new, readback=True, persisted=True,
                                config_valid=True, clean_close=True, save_invoked=old != new,
                                config_sha256="c" * 64)
                    for phase in ("before", "after"):
                        pic = f"{host}-{trial}-{phase}.png"
                        fixture[pic] = (b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"
                                        + struct.pack(">II", 320, 240) + pic.encode())
                        case[f"{phase}_screenshot"] = dict(file=pic, width=320, height=240, pid=trial,
                            sha256=hashlib.sha256(fixture[pic]).hexdigest().upper())
                    receipt["cases"].append(case)
        if name in INSTALLED_LAUNCH_RECEIPTS:
            label = "installed-settings-F8.png"
            path = Path(name).with_name(label).as_posix()
            fixture[path] = (b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"
                             + struct.pack(">II", 400, 320) + path.encode())
            screen = dict(file=label, width=400, height=320, pid=42,
                          sha256=hashlib.sha256(fixture[path]).hexdigest().upper())
            receipt["launches"] = [{
                "mode": mode, "image_identity_verified": True, "injected_activation_rejected": True,
                "daemon_exited": True, "worker_observed": mode != "off",
                "observed_worker_exited": mode != "off", "settings_screenshot": screen if mode == "F8" else None,
                "click_count": 0, "rejection_samples": 88,
            } for mode in LAUNCH_MODES]
        if name == "semantic-winget-installed-identity.json":
            receipt["members"] = [
                dict(member=k, expected_bytes=len(k), installed_bytes=len(k),
                     expected_sha256=hashlib.sha256(k.encode()).hexdigest().upper(),
                     installed_sha256=hashlib.sha256(k.encode()).hexdigest(), matched=True, issues=[])
                for k in sorted(ARCHIVE_MEMBERS)
            ]
        receipt.update(failures=[], primary_error=None, cleanup_error=None, restoration_errors=[])
        fixture[name] = json.dumps(receipt).encode("utf-16" if hash_key is None else "utf-8")

    def read(name):
        if name not in fixture:
            raise FileNotFoundError(name)
        return fixture[name]

    assert artifact_errors(read, source) == ([], sha)
    # An internally consistent checksum and six files are insufficient if the
    # package layout is wrong or the extraction evidence describes other bytes.
    wrong = io.BytesIO()
    with zipfile.ZipFile(wrong, "w") as z:
        for key in sorted(ARCHIVE_MEMBERS):
            z.writestr("nested/README.md" if key == "README.md" else key, key.encode())
    invalid_layout, _ = artifact_errors(lambda k: wrong.getvalue() if k == ARCHIVE else read(k), source)
    assert "semantic candidate ZIP does not have the six distinct expected root members" in invalid_layout
    archive_result = "semantic-release-archive-result.json"
    forged = json.loads(fixture[archive_result])
    for row in forged["members"]:
        if row["name"] in {"clickless.exe", "clickless-settings.exe"}:
            row["sha256"] = "1" * 64
    substitutions, _ = artifact_errors(lambda k: json.dumps(forged).encode() if k == archive_result else read(k), source)
    assert sorted(substitutions) == sorted(
        f"{archive_result}: {k} does not match ZIP member bytes"
        for k in ("clickless.exe", "clickless-settings.exe")
    ), substitutions
    duplicate = json.loads(fixture[archive_result])
    duplicate["members"] = [r for r in duplicate["members"] if r["name"] != "LICENSE-MIT"]
    duplicate["members"].append(duplicate["members"][0])
    row_errors, _ = artifact_errors(lambda k: json.dumps(duplicate).encode() if k == archive_result else read(k), source)
    assert row_errors == [f"{archive_result}: unexpected or duplicate member record",
                          f"{archive_result}: missing member record LICENSE-MIT"], row_errors
    wrong_source, _ = artifact_errors(read, "5" * 40)
    assert wrong_source == [f"{archive_result}: source_sha does not match the workflow checkout"]
    settings, installed = "semantic-settings-hosts-result.json", "semantic-winget-installed-identity.json"

    def change_receipt(name, mutate):
        raw = fixture[name]
        doc = json.loads(raw.decode("utf-16") if raw.startswith((b"\xff\xfe", b"\xfe\xff")) else raw)
        mutate(doc)
        return artifact_errors(lambda k: json.dumps(doc).encode() if k == name else read(k), source)[0]

    for mutant, message in (
        (lambda d: d.update(cases=[]), "need all eight native WinUI/GPUI settings trials"),
        (lambda d: d["cases"][4].update(host="WinUI"), "GPUI trial 1: native transition missing"),
        (lambda d: d["cases"][-1].update(save_invoked=True), "GPUI trial 4: wrong Save evidence"),
        (lambda d: d["cases"][0]["after_screenshot"].update(pid=99), "screenshot owner changed"),
        (lambda d: d["cases"][0]["after_screenshot"].update(file="../outside.png"), "missing expected after screenshot"),
    ):
        assert any(message in error for error in change_receipt(settings, mutant)), message
    for mutant, message in (
        (lambda d: d["members"].pop(), "missing installed member"),
        (lambda d: d["members"].append(d["members"][0]), "duplicate installed member"),
        (lambda d: d["members"][0].update(installed_sha256="f" * 64), "installed identity does not match"),
        (lambda d: d["members"][0].update(matched=1), "oracle did not verify"),
    ):
        assert any(message in error for error in change_receipt(installed, mutant)), message
    changed_image, _ = artifact_errors(
        lambda k: read(k) + b"altered" if k == "WinUI-1-after.png" else read(k), source)
    assert changed_image == [f"{settings}: WinUI trial 1: WinUI-1-after.png: screenshot bytes or SHA256 do not match the captured PNG"]
    duplicate_json, _ = artifact_errors(
        lambda k: read(k).replace(b'"source_sha":', b'"source_sha":null,"source_sha":')
        if k == archive_result else read(k), source)
    assert duplicate_json == [f"{archive_result}: invalid JSON or encoding"]

    for lane in INSTALLED_LAUNCH_RECEIPTS:
        for mutate, message in (
            (lambda d: d.update(direct_installed_path=False), "direct_installed_path is not true"),
            (lambda d: d.update(launches=[]), "need an observed installed launch"),
            (lambda d: d["launches"][-1].update(mode="F9"), "wrong installed launch sequence"),
            (lambda d: d["launches"][2].update(observed_worker_exited=False), "wrong observed_worker_exited"),
            (lambda d: d["launches"][0].update(worker_observed=True), "wrong worker_observed evidence"),
            (lambda d: d["launches"][2].update(injected_activation_rejected=False), "input rejection"),
            (lambda d: d["launches"][1].update(click_count=False), "sampled zero-click evidence"),
            (lambda d: d["launches"][1].update(settings_screenshot=None), "missing direct installed Settings"),
        ):
            assert any(message in fail for fail in change_receipt(lane, mutate)), (lane, message)

    missing_launch, _ = artifact_errors(
        lambda k: read(k) if k != INSTALLED_LAUNCH_RECEIPTS[1] else read("missing_scoop"), source)
    assert missing_launch == [f"{INSTALLED_LAUNCH_RECEIPTS[1]}: unreadable or missing (FileNotFoundError)"]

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
    errors, _ = artifact_errors(read, source)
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
    parser.add_argument("--expected-source", help="exact workflow checkout SHA (PR merge SHA on pull_request)")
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
        if args.expected_source is None:
            parser.error("--verify-artifact requires --expected-source")
        verify_artifact(args.verify_artifact, args.expected_source)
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
        wrong_source = source.replace('--expected-source "$GITHUB_SHA"', '--expected-source "$GITHUB_HEAD_SHA"', 1)
        if not gate_errors(wrong_source, args.tier):
            raise ValueError("negative fixture failed to catch non-checkout SHA")
        for old, new in (
            ("-DiscoverOnly -ExpectedSha", "-ParityOnly -ExpectedSha"),
            ("--cold-readiness", "--optional-cold-readiness"),
            ("cargo build --release --locked -p clickless --bin clickless",
             "cargo build --locked -p clickless --bin clickless"),
            ("preflight-semantic, preflight-discover, build-test", "preflight-semantic, build-test"),
        ):
            if not gate_errors(source.replace(old, new, 1), args.tier):
                raise ValueError(f"negative fixture failed to catch a weakened Discover gate: {old}")
        if args.tier == "parity":
            for old, new, expected in (
                (" && needs.build-test.result == 'success'", "", "successful native matrix"),
                ("needs: [fmt, build-test]", "needs: [fmt]", "successful native matrix"),
                ("macos-15, macos-15-intel]", "macos-latest, macos-15-intel]", "pinned macOS 15 Arm64"),
                ("macos-15, macos-15-intel]", "macos-15-intel, macos-15-intel]", "pinned macOS 15 Arm64"),
                ("target/release/native-proof.json", "target/release/unbound-proof.json", "retain both architectures"),
                ("check_native_macos_bundle.py verify", "check_native_macos_bundle.py self-test",
                 "consume both exact-run native artifacts"),
            ):
                mutant = source.replace(old, new, 1)
                if mutant == source or not any(expected in err for err in gate_errors(mutant, args.tier)):
                    raise ValueError(f"negative fixture failed to detect weakened Mac proof: {old}")
            removed = source.replace("      - name: Independent WPF nested-scroll native fixture",
                                     "      - name: Removed WPF gate", 1)
            if not gate_errors(removed, args.tier):
                raise ValueError("negative fixture failed to catch removed parity gate")
            for old, new in (
                ("-DoubleClickOnly -ExpectedSha (git rev-parse HEAD)", "-DoubleClickOnly"),
                ("-ControlClickOnly -ExpectedSha (git rev-parse HEAD)", "-ControlClickOnly"),
                ("      - name: Independent native double-click and stale-second-tap fixture",
                 "      - name: Omitted native double-click fixture"),
            ):
                mutant = source.replace(old, new, 1)
                if mutant == source or not gate_errors(mutant, args.tier):
                    raise ValueError("negative fixture failed to catch missing double-click acceptance")
            combined_title = f"      - name: {COMBINED_SCROLL_STEP}"
            for old, new in (
                (combined_title, "      - name: Omitted combined acceptance"),
                ("-FromSearchFollow -ExpectedSha (git rev-parse HEAD)", "-FromSearchFollow"),
                (combined_title + "\n", combined_title + "\n        continue-on-error: true\n"),
            ):
                mutant = source.replace(old, new, 1)
                if mutant == source or not gate_errors(mutant, args.tier):
                    raise ValueError("negative fixture failed to catch weakened combined acceptance")
            for old, replacement in (
                ("github.event.pull_request.draft == true", "true"),
                ("github.event.pull_request.head.repo.full_name == github.repository", "true"),
                ("matrix.os)", "github.run_attempt)"),
                ("      cancel-in-progress: false", "      cancel-in-progress: true"),
            ):
                job_guard = source.index("    concurrency:", source.index("  preflight-semantic:"))
                mutated = source[:job_guard] + source[job_guard:].replace(old, replacement, 1)
                if not any("independent active job queue" in err for err in gate_errors(mutated, args.tier)):
                    raise ValueError(f"negative control failed to protect scoped job scheduling: {old}")
            for old, new in (
                ("github.event.pull_request.draft == true", "true"),
                ("github.event.pull_request.number == 43", "true"),
                ("github.event.pull_request.head.repo.full_name == github.repository", "true"),
                ("steps.semantic_cli_check.outcome == 'success'", "true"),
            ):
                # Don't mutate a coincidentally identical guard in concurrency.
                diagnostic_steps = source[source.index("      - name: Windows semantic build without fixture input"):]
                if not production_diagnostic_errors(diagnostic_steps.replace(old, new, 1)):
                    raise ValueError(f"negative control failed to catch widened diagnostics: {old}")
            mutable = source.replace(
                r"$env:RUNNER_TEMP\semantic-fixture-bin\clickless.exe",
                r"$env:GITHUB_WORKSPACE\target\debug\clickless.exe",
                1,
            )
            unhashed = source.replace("$sha256 -cne $env:CLICKLESS_FIXTURE_SHA256", "$false", 1)
            if not fixture_isolation_errors(mutable) or not fixture_isolation_errors(unhashed):
                raise ValueError("negative control failed to catch reused or unaudited fixture")

    print(f"Semantic {args.tier} workflow gate inventory and self-tests passed")

if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError, json.JSONDecodeError, zipfile.BadZipFile) as exc:
        print(f"SEMANTIC-CI-GATE-FAIL: {exc}", file=sys.stderr)
        sys.exit(1)
