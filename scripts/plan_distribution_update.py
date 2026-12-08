#!/usr/bin/env python3
"""Read-only package update planning. Never pushes, creates PRs or merges."""
import argparse
import base64
import json
import re
import subprocess
from pathlib import Path
from verify_distribution_bundle import verify

TARGETS = {
    "smresponsibilities/scoop-bucket": {
        "bucket/clickless.json": "scoop/bucket/clickless.json"},
    "smresponsibilities/homebrew-tap": {
        "Casks/clickless.rb": "homebrew/Casks/clickless.rb",
        "Formula/clickless-linux.rb": "homebrew/Formula/clickless-linux.rb"},
}


def version_key(version):
    if not isinstance(version, str) or not re.fullmatch(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)", version):
        raise ValueError("Invalid stable version")
    return tuple(map(int, version.split(".")))


def current_version(path, data):
    text = data.decode("utf-8")
    if path.endswith(".json"):
        manifest = json.loads(text)
        url = manifest["architecture"]["64bit"]["url"]
        version = manifest["version"]
        expected = f"https://github.com/smresponsibilities/clickless/releases/download/v{version}/Clickless-windows-x64.zip"
        if url != expected:
            raise ValueError("Unexpected existing Scoop package identity")
    else:
        matches = re.findall(r'^\s*version "([^"]+)"\s*$', text, re.M)
        if len(matches) != 1:
            raise ValueError("Expected one existing Homebrew version")
        version = matches[0]
        identity = 'cask "clickless" do' if path.startswith("Casks/") else "class ClicklessLinux < Formula"
        expected_url = ("https://github.com/smresponsibilities/clickless/releases/download/v#{version}/Clickless-macos.zip"
                        if path.startswith("Casks/") else
                        f"https://github.com/smresponsibilities/clickless/releases/download/v{version}/Clickless-linux-x64.tar.gz")
        urls = re.findall(r'^\s*url "([^"]+)"\s*
            raise ValueError("Unexpected existing Homebrew package identity")
    version_key(version)
    return version


def decide(path, old, proposed, version):
    version_key(version)
    if current_version(path, proposed) != version:
        raise ValueError("Candidate version differs from plan")
    if old is None:
        return "add"
    previous = current_version(path, old)
    if version_key(previous) > version_key(version):
        raise ValueError(f"Refusing downgrade: {path} {previous} -> {version}")
    if previous == version:
        if old != proposed:
            raise ValueError(f"Same-version package changed: {path}; manual review required")
        return "unchanged"
    return "update"


def plan_target(mapping, existing, root, version, pulls, branch_exists):
    changes = {path: decide(path, existing.get(path), (root / source).read_bytes(), version)
               for path, source in mapping.items()}
    if all(action == "unchanged" for action in changes.values()):
        state = "unchanged"
    elif pulls:
        state = "existing-pr-review"
    elif branch_exists:
        state = "existing-branch-review"
    else:
        state = "ready-for-owner-review"
    return {"state": state, "files": changes, "existing_prs": pulls}


def api(endpoint, paginated=False):
    args = ["gh", "api"]
    if paginated:
        args.extend(["--paginate", "--slurp"])
    result = json.loads(subprocess.check_output([*args, endpoint], timeout=60))
    if paginated:
        if not isinstance(result, list) or any(not isinstance(p, list) for p in result):
            raise ValueError("Invalid paginated API response")
        return [entry for page in result for entry in page]
    return result


def snapshot(repo, mapping, branch):
    base = api(f"repos/{repo}/git/ref/heads/main")["object"]["sha"]
    if not re.fullmatch(r"[a-f0-9]{40}", base):
        raise ValueError("Invalid destination commit")
    tree = api(f"repos/{repo}/git/trees/{base}?recursive=1")
    if tree.get("truncated") is not False:
        raise ValueError("Destination tree is incomplete")
    entries = {entry["path"]: entry for entry in tree["tree"]}
    existing = {}
    for path in mapping:
        if path not in entries:
            continue
        entry = entries[path]
        if entry["type"] != "blob" or entry["mode"] != "100644":
            raise ValueError(f"Unexpected destination file type: {path}")
        blob = api(f"repos/{repo}/git/blobs/{entry['sha']}")
        if blob["encoding"] != "base64":
            raise ValueError("Unexpected destination blob encoding")
        data = base64.b64decode("".join(blob["content"].split()), validate=True)
        if len(data) != blob["size"]:
            raise ValueError("Destination blob length mismatch")
        existing[path] = data
    pulls = api(f"repos/{repo}/pulls?state=all&head=smresponsibilities:{branch}&per_page=100", True)
    # Include other branch names that already propose one of the candidate files.
    open_pulls = api(f"repos/{repo}/pulls?state=open&per_page=100", True)
    known = {p["number"] for p in pulls}
    for pull in open_pulls:
        if pull["number"] in known:
            continue
        files = api(f"repos/{repo}/pulls/{pull['number']}/files?per_page=100", True)
        if any(f["filename"] in mapping or f.get("previous_filename") in mapping for f in files):
            pulls.append(pull)
    refs = api(f"repos/{repo}/git/matching-refs/heads/{branch}")
    exists = any(ref["ref"] == "refs/heads/" + branch for ref in refs)
    return base, existing, [{"number": p["number"], "state": p["state"], "url": p["html_url"]} for p in pulls], exists


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("candidate", type=Path, nargs="?")
    p.add_argument("version", nargs="?")
    p.add_argument("--probe", action="store_true", help="Read destination state without a release or package proposal")
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    if args.probe:
        import tomllib
        if args.candidate is not None or args.version is not None:
            p.error("Probe reads workspace version; do not pass candidate or version")
        args.version = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"]
    elif args.candidate is None or args.version is None:
        p.error("Candidate and version required unless probing")
    version_key(args.version)
    if not args.probe:
        verify(args.candidate, args.version, public=True)
    branch = "automation/clickless-" + args.version
    result = {"version": args.version, "branch": branch, "mode": "destination-probe" if args.probe else "read-only-owner-review", "targets": {}}
    for repo, mapping in TARGETS.items():
        base, existing, pulls, exists = snapshot(repo, mapping, branch)
        if args.probe:
            result["targets"][repo] = {"base_sha": base, "existing_files": sorted(existing),
                                       "existing_prs": pulls, "branch_exists": exists}
        else:
            result["targets"][repo] = dict(plan_target(mapping, existing, args.candidate, args.version, pulls, exists),
                                           base_sha=base)
    output = json.dumps(result, indent=2, sort_keys=True) + "\n"
    args.out.write_text(output, encoding="utf-8")
    print(output, end="")


if __name__ == "__main__":
    main()
, text, re.M)
        if not text.startswith(identity + "\n") or urls != [expected_url]:
            raise ValueError("Unexpected existing Homebrew package identity")
    version_key(version)
    return version


def decide(path, old, proposed, version):
    version_key(version)
    if current_version(path, proposed) != version:
        raise ValueError("Candidate version differs from plan")
    if old is None:
        return "add"
    previous = current_version(path, old)
    if version_key(previous) > version_key(version):
        raise ValueError(f"Refusing downgrade: {path} {previous} -> {version}")
    if previous == version:
        if old != proposed:
            raise ValueError(f"Same-version package changed: {path}; manual review required")
        return "unchanged"
    return "update"


def plan_target(mapping, existing, root, version, pulls, branch_exists):
    changes = {path: decide(path, existing.get(path), (root / source).read_bytes(), version)
               for path, source in mapping.items()}
    if all(action == "unchanged" for action in changes.values()):
        state = "unchanged"
    elif pulls:
        state = "existing-pr-review"
    elif branch_exists:
        state = "existing-branch-review"
    else:
        state = "ready-for-owner-review"
    return {"state": state, "files": changes, "existing_prs": pulls}


def api(endpoint, paginated=False):
    args = ["gh", "api"]
    if paginated:
        args.extend(["--paginate", "--slurp"])
    result = json.loads(subprocess.check_output([*args, endpoint], timeout=60))
    if paginated:
        if not isinstance(result, list) or any(not isinstance(p, list) for p in result):
            raise ValueError("Invalid paginated API response")
        return [entry for page in result for entry in page]
    return result


def snapshot(repo, mapping, branch):
    base = api(f"repos/{repo}/git/ref/heads/main")["object"]["sha"]
    if not re.fullmatch(r"[a-f0-9]{40}", base):
        raise ValueError("Invalid destination commit")
    tree = api(f"repos/{repo}/git/trees/{base}?recursive=1")
    if tree.get("truncated") is not False:
        raise ValueError("Destination tree is incomplete")
    entries = {entry["path"]: entry for entry in tree["tree"]}
    existing = {}
    for path in mapping:
        if path not in entries:
            continue
        entry = entries[path]
        if entry["type"] != "blob" or entry["mode"] != "100644":
            raise ValueError(f"Unexpected destination file type: {path}")
        blob = api(f"repos/{repo}/git/blobs/{entry['sha']}")
        if blob["encoding"] != "base64":
            raise ValueError("Unexpected destination blob encoding")
        data = base64.b64decode("".join(blob["content"].split()), validate=True)
        if len(data) != blob["size"]:
            raise ValueError("Destination blob length mismatch")
        existing[path] = data
    pulls = api(f"repos/{repo}/pulls?state=all&head=smresponsibilities:{branch}&per_page=100", True)
    # Include other branch names that already propose one of the candidate files.
    open_pulls = api(f"repos/{repo}/pulls?state=open&per_page=100", True)
    known = {p["number"] for p in pulls}
    for pull in open_pulls:
        if pull["number"] in known:
            continue
        files = api(f"repos/{repo}/pulls/{pull['number']}/files?per_page=100", True)
        if any(f["filename"] in mapping or f.get("previous_filename") in mapping for f in files):
            pulls.append(pull)
    refs = api(f"repos/{repo}/git/matching-refs/heads/{branch}")
    exists = any(ref["ref"] == "refs/heads/" + branch for ref in refs)
    return base, existing, [{"number": p["number"], "state": p["state"], "url": p["html_url"]} for p in pulls], exists


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("candidate", type=Path, nargs="?")
    p.add_argument("version", nargs="?")
    p.add_argument("--probe", action="store_true", help="Read destination state without a release or package proposal")
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    if args.probe:
        import tomllib
        if args.candidate is not None or args.version is not None:
            p.error("Probe reads workspace version; do not pass candidate or version")
        args.version = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"]
    elif args.candidate is None or args.version is None:
        p.error("Candidate and version required unless probing")
    version_key(args.version)
    if not args.probe:
        verify(args.candidate, args.version, public=True)
    branch = "automation/clickless-" + args.version
    result = {"version": args.version, "branch": branch, "mode": "destination-probe" if args.probe else "read-only-owner-review", "targets": {}}
    for repo, mapping in TARGETS.items():
        base, existing, pulls, exists = snapshot(repo, mapping, branch)
        if args.probe:
            result["targets"][repo] = {"base_sha": base, "existing_files": sorted(existing),
                                       "existing_prs": pulls, "branch_exists": exists}
        else:
            result["targets"][repo] = dict(plan_target(mapping, existing, args.candidate, args.version, pulls, exists),
                                           base_sha=base)
    output = json.dumps(result, indent=2, sort_keys=True) + "\n"
    args.out.write_text(output, encoding="utf-8")
    print(output, end="")


if __name__ == "__main__":
    main()
