#!/usr/bin/env python3
"""Get genuine CI archives for isolated package tests; never produce public manifests."""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import zipfile
from pathlib import Path
from tempfile import TemporaryDirectory
from prepare_distribution import NAMES, render, validate_unix, audit_linux_archive
from prepare_winget import verify_archive
from release_candidate import verify_candidate

REPO = "smresponsibilities/clickless"
ARTIFACTS = dict(zip(NAMES, ("clickless-release-Windows", "clickless-release-Linux", "clickless-macos-universal")))

def api(path):
    return subprocess.check_output(["gh", "api", path], timeout=180)

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--run")
    p.add_argument("--sha", required=True)
    p.add_argument("--candidate-dir", type=Path)
    p.add_argument("--archive", choices=NAMES, required=True)
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args()
    import tomllib
    version = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"]
    if a.candidate_dir is not None:
        if a.run is not None or a.sha != os.environ.get("GITHUB_SHA"):
            raise ValueError("Candidate must come from this exact workflow checkout")
        sums = verify_candidate(a.candidate_dir)
        a.out.mkdir(parents=True, exist_ok=False)
        archive = a.out / a.archive
        shutil.copyfile(a.candidate_dir / a.archive, archive)
        sha = sums[a.archive]
        if hashlib.sha256(archive.read_bytes()).hexdigest() != sha:
            raise ValueError("Copied candidate checksum mismatch")
        entry = {"id": None}
        digest = None
    else:
        if a.run is None:
            p.error("--run required for historical CI mode")
        if not re.fullmatch(r"[0-9]+", a.run) or not re.fullmatch(r"[a-f0-9]{40}", a.sha):
            raise ValueError("Invalid source run or commit")
        run = json.loads(api(f"repos/{REPO}/actions/runs/{a.run}"))
        if (run["head_sha"] != a.sha or run["conclusion"] != "success"
                or run["status"] != "completed" or run["path"].split("@")[0] != ".github/workflows/ci.yml"
                or run["head_repository"]["full_name"] != REPO):
            raise ValueError("Source is not the exact successful first-party CI run")
        subprocess.run(["git", "merge-base", "--is-ancestor", a.sha, "origin/main"], check=True)
        # Require identical runtime/build inputs to this checkout, not just any successful historical run.
        subprocess.run(["git", "diff", "--exit-code", a.sha, "HEAD", "--",
                        "Cargo.toml", "Cargo.lock", "crates", "assets", ".github/workflows/ci.yml",
                        "scripts/bundle-macos.sh", "scripts/package-macos.sh"], check=True)
        matches = json.loads(api(f"repos/{REPO}/actions/runs/{a.run}/artifacts?name={ARTIFACTS[a.archive]}&per_page=100"))
        if matches["total_count"] != 1 or len(matches["artifacts"]) != 1:
            raise ValueError("Expected exactly one named CI artifact")
        entry = matches["artifacts"][0]
        if entry["expired"] or entry["name"] != ARTIFACTS[a.archive]:
            raise ValueError("Wrong or expired CI artifact")
        raw = api(f"repos/{REPO}/actions/artifacts/{entry['id']}/zip")
        digest = hashlib.sha256(raw).hexdigest()
        if entry["digest"] != "sha256:" + digest or len(raw) != entry["size_in_bytes"]:
            raise ValueError("CI artifact digest or size mismatch")
        a.out.mkdir(parents=True, exist_ok=False)
        archive = a.out / a.archive
        with TemporaryDirectory() as tmp:
            outer = Path(tmp)/"artifact.zip"
            outer.write_bytes(raw)
            with zipfile.ZipFile(outer) as z:
                members = [n for n in z.namelist() if not n.endswith("/")]
                if members.count(a.archive) != 1 or any(n not in {a.archive, a.archive+".sha256"} for n in members):
                    raise ValueError("Unexpected CI archive contents")
                archive.write_bytes(z.read(a.archive))
                sha = hashlib.sha256(archive.read_bytes()).hexdigest()
                if a.archive+".sha256" in members:
                    if z.read(a.archive+".sha256").decode().split() != [sha, a.archive]:
                        raise ValueError("Inner archive checksum mismatch")
    if a.archive == NAMES[0]:
        verify_archive(archive, f"{sha}  {a.archive}\n", {"digest": "sha256:"+sha, "size": archive.stat().st_size})
    else:
        validate_unix(archive, a.archive == NAMES[2], version)
        if a.archive == NAMES[1]:
            audit_linux_archive(archive, a.out.parent/"prepublication-elf")
    # Local-only definitions are generated separately from production candidates.
    # Unused platform hashes never become files or artifacts.
    hashes = {n: sha if n == a.archive else hashlib.sha256(n.encode()).hexdigest() for n in NAMES}
    files = render(version, hashes)
    selected = {NAMES[0]:"scoop/bucket/clickless.json", NAMES[1]:"homebrew/Formula/clickless-linux.rb",
                NAMES[2]:"homebrew/Casks/clickless.rb"}[a.archive]
    content = files[selected]
    if a.archive == NAMES[2]:
        url = f"https://github.com/{REPO}/releases/download/v#{{version}}/{a.archive}"
    else:
        url = f"https://github.com/{REPO}/releases/download/v{version}/{a.archive}"
    if content.count(url) != 1:
        raise ValueError("Unexpected candidate URL")
    local = a.out.parent/"local-packages"/selected
    local.parent.mkdir(parents=True)
    local.write_text(content.replace(url, "http://127.0.0.1:8765/"+a.archive), encoding="utf-8")
    (a.out.parent/"source-evidence.json").write_text(json.dumps({
        "source_run": a.run or os.environ.get("GITHUB_RUN_ID"), "source_sha": a.sha, "artifact_id": entry["id"], "artifact_sha256": digest,
        "archive": a.archive, "archive_sha256": sha, "version": version, "mode": "same-run-candidate" if a.candidate_dir is not None else "prepublication-loopback-only"
    }, indent=2)+"\n")
    print(f"Verified real CI archive {a.archive}, {sha}, version {version}")

if __name__ == "__main__":
    main()
