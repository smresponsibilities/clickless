#!/usr/bin/env python3
"""Verify exact assembled release bytes and read back the unpublished draft."""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from prepare_distribution import NAMES, parse_sums, STABLE

def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()

def regular(path):
    return path.is_file() and not path.is_symlink() and path.stat().st_size > 0

def verify_candidate(root):
    expected = set(NAMES) | {"SHA256SUMS.txt"}
    if {p.name for p in root.iterdir()} != expected:
        raise ValueError("Unexpected candidate file set")
    if not all(regular(root / name) for name in expected):
        raise ValueError("Missing or unsafe candidate file")
    sums = parse_sums((root / "SHA256SUMS.txt").read_text(encoding="utf-8"))
    for name, sha in sums.items():
        if digest(root / name) != sha:
            raise ValueError(f"Candidate checksum mismatch: {name}")
    return sums

def assemble_candidate(source, root):
    import shutil
    groups = {"windows": {"Clickless-windows-x64.zip"},
              "linux": {"Clickless-linux-x64.tar.gz"},
              "macos": {"Clickless-macos.zip", "Clickless-macos.zip.sha256"}}
    if {p.name for p in source.iterdir()} != set(groups):
        raise ValueError("Unexpected platform artifact directories")
    for group, expected in groups.items():
        folder = source / group
        if (not folder.is_dir() or folder.is_symlink()
                or {p.name for p in folder.iterdir()} != expected
                or not all(regular(folder / n) for n in expected)):
            raise ValueError("Wrong artifact producer or unexpected contents: " + group)
    mac = source / "macos" / "Clickless-macos.zip"
    if (mac.with_name(mac.name + ".sha256").read_text(encoding="ascii").split()
            != [digest(mac), mac.name]):
        raise ValueError("Mac archive checksum mismatch")
    root.mkdir(exist_ok=False)
    for group, expected in groups.items():
        for name in expected.intersection(NAMES):
            with (root / name).open("xb") as out, (source / group / name).open("rb") as inp:
                shutil.copyfileobj(inp, out)
    (root / "SHA256SUMS.txt").write_text("".join(
        f"{digest(root / name)}  {name}\n" for name in NAMES), encoding="ascii")
    return verify_candidate(root)

def verify_deb(root, version):
    name = f"clickless_{version}-1_amd64.deb"
    sums = name + ".sha256"
    if {p.name for p in root.iterdir()} != {name, sums}:
        raise ValueError("Unexpected deb asset set")
    if not all(regular(root / n) for n in (name, sums)):
        raise ValueError("Unsafe deb asset")
    if (root / sums).read_text(encoding="utf-8").split() != [digest(root / name), name]:
        raise ValueError("Deb checksum mismatch")
    return [root / name, root / sums]

def gh_json(*args):
    return json.loads(subprocess.check_output(["gh", "api", *args], timeout=120))

def verify_draft(repo, tag, root, deb):
    if repo != "smresponsibilities/clickless" or not STABLE.fullmatch(tag):
        raise ValueError("Unexpected draft identity")
    verify_candidate(root)
    paths = list(root.iterdir()) + verify_deb(deb, tag[1:])
    expected = {p.name: p for p in paths}
    pages = gh_json("--paginate", "--slurp", f"repos/{repo}/releases?per_page=100")
    matches = [r for page in pages for r in page if r["tag_name"] == tag]
    if len(matches) != 1 or matches[0]["draft"] is not True or matches[0]["prerelease"] is not False:
        raise ValueError("Expected exactly one unpublished stable draft")
    release = matches[0]
    assets = release["assets"]
    if len(assets) != len(expected) or {a["name"] for a in assets} != set(expected):
        raise ValueError("Draft asset set differs from tested candidate")
    with TemporaryDirectory() as tmp:
        for asset in assets:
            source = expected[asset["name"]]
            sha = digest(source)
            if asset["size"] != source.stat().st_size or asset.get("digest") != "sha256:" + sha:
                raise ValueError(f"Draft metadata mismatch: {source.name}")
            target = Path(tmp) / source.name
            with target.open("wb") as stream:
                subprocess.run(["gh", "api", "-H", "Accept: application/octet-stream",
                                f"repos/{repo}/releases/assets/{asset['id']}"],
                               stdout=stream, timeout=180, check=True)
            if target.stat().st_size != source.stat().st_size or digest(target) != sha:
                raise ValueError(f"Draft readback mismatch: {source.name}")
    return {"tag": tag, "release_id": release["id"], "draft": True,
            "assets": {name: digest(path) for name, path in sorted(expected.items())}}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--assemble", type=Path)
    parser.add_argument("--deb", type=Path)
    parser.add_argument("--repo")
    parser.add_argument("--tag")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    if args.assemble:
        if any((args.deb, args.repo, args.tag, args.report)):
            parser.error("Assembly and draft verification are separate modes")
        assemble_candidate(args.assemble, args.candidate)
    elif args.deb or args.repo or args.tag or args.report:
        if not all((args.deb, args.repo, args.tag, args.report)):
            parser.error("Draft verification requires all four options")
        report = verify_draft(args.repo, args.tag, args.candidate, args.deb)
        args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    else:
        verify_candidate(args.candidate)

if __name__ == "__main__":
    main()
