#!/usr/bin/env python3
"""Plan a targeted retry of a cancelled prepublication job; never publish."""
import argparse
import json
import re
import subprocess

REPO = "smresponsibilities/clickless"
MAC = "installed-packages / installed (macos-latest, Clickless-macos.zip)"
CANDIDATE = "clickless-release-candidate"


def plan(run, jobs, artifacts, expected_sha):
    if not re.fullmatch(r"[0-9a-f]{40}", expected_sha):
        raise ValueError("Full expected source SHA required")
    if (run.get("head_sha") != expected_sha or run.get("head_branch") != "main"
            or run.get("event") != "workflow_dispatch"
            or run.get("path", "").split("@")[0] != ".github/workflows/release.yml"
            or run.get("head_repository", {}).get("full_name") != REPO
            or run.get("status") != "completed" or run.get("conclusion") != "failure"):
        raise ValueError("Not the exact completed failed manual release run")
    by_name = {j["name"]: j for j in jobs}
    if len(by_name) != len(jobs):
        raise ValueError("Duplicate job names")
    target = by_name.get(MAC, {})
    if target.get("conclusion") != "cancelled" or target.get("status") != "completed":
        raise ValueError("macOS job was not cancelled; inspect real failures")
    for name in ("validate", "assemble", "tested-builds / universal-macos", "ubuntu-deb / package",
                 "installed-packages / installed (windows-latest, Clickless-windows-x64.zip)",
                 "installed-packages / installed (ubuntu-24.04, Clickless-linux-x64.tar.gz)"):
        if by_name.get(name, {}).get("conclusion") != "success":
            raise ValueError(f"Required successful job missing: {name}")
    for job in jobs:
        if job is target:
            continue
        expected = "skipped" if job["name"] == "draft-release" else "success"
        if job.get("status") != "completed" or job.get("conclusion") != expected:
            raise ValueError(f"Unexpected job status: {job['name']}")
    if by_name.get("draft-release", {}).get("conclusion") != "skipped":
        raise ValueError("Manual run must not publish")
    candidates = [a for a in artifacts if a.get("name") == CANDIDATE]
    if (len(candidates) != 1 or candidates[0].get("expired") is not False
            or not re.fullmatch(r"sha256:[0-9a-f]{64}", candidates[0].get("digest") or "")
            or not isinstance(candidates[0].get("size_in_bytes"), int)
            or candidates[0]["size_in_bytes"] <= 0):
        raise ValueError("No unique retained checksummed candidate")
    if not isinstance(target.get("id"), int) or target["id"] <= 0:
        raise ValueError("Invalid retry job ID")
    return {"run_id": run["id"], "source_sha": expected_sha, "job_id": target["id"],
            "artifact_id": candidates[0]["id"], "artifact_digest": candidates[0]["digest"],
            "command": ["gh", "run", "rerun", str(run["id"]), "--job", str(target["id"]), "--repo", REPO]}


def api(endpoint):
    return json.loads(subprocess.check_output(["gh", "api", endpoint], timeout=60))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=int)
    parser.add_argument("sha")
    args = parser.parse_args()
    if args.run <= 0:
        parser.error("Positive run ID required")
    root = f"repos/{REPO}/actions/runs/{args.run}"
    run = api(root)
    jobs = api(root + "/jobs?per_page=100&filter=latest")
    artifacts = api(root + "/artifacts?per_page=100")
    if jobs["total_count"] != len(jobs["jobs"]) or artifacts["total_count"] != len(artifacts["artifacts"]):
        raise ValueError("Incomplete run evidence; refuse retry")
    if run["id"] != args.run:
        raise ValueError("Unexpected run ID")
    print(json.dumps(plan(run, jobs["jobs"], artifacts["artifacts"], args.sha), indent=2))


if __name__ == "__main__":
    main()
