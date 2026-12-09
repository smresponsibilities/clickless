#!/usr/bin/env python3
"""Prepare package candidates from official public stable assets. Never publishes."""
import argparse
import hashlib
import json
import os
import plistlib
import stat
import subprocess
import re
import tarfile
import zipfile
from pathlib import Path, PurePosixPath
from tempfile import TemporaryDirectory

from prepare_winget import read_url, verify_archive

REPO = "smresponsibilities/clickless"
API = "https://api.github.com/repos/" + REPO
NAMES = ("Clickless-windows-x64.zip", "Clickless-linux-x64.tar.gz", "Clickless-macos.zip")
BIN = ("clickless", "clicklessctl", "clickless-settings")
HOME = "https://shivammahajan.com/clickless/"
STABLE = re.compile(r"v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\Z")


def stable(release):
    return bool(STABLE.fullmatch(release.get("tag_name", "")) and
            release.get("draft") is False and release.get("prerelease") is False
            and release.get("published_at"))


def assets(release):
    if not stable(release):
        raise ValueError("Not a public stable release")
    base = f"https://github.com/{REPO}/releases/download/{release['tag_name']}/"
    result = {}
    for name in (*NAMES, "SHA256SUMS.txt"):
        matches = [a for a in release["assets"] if a["name"] == name]
        if len(matches) != 1 or matches[0]["browser_download_url"] != base + name:
            raise ValueError(f"Missing or mismatched release asset: {name}")
        result[name] = matches[0]
    return result


def verify_bytes(data, asset):
    sha = hashlib.sha256(data).hexdigest()
    if len(data) != asset.get("size") or asset.get("digest") != "sha256:" + sha:
        raise ValueError(f"Asset digest/size mismatch: {asset['name']}")
    return sha


def parse_sums(text):
    result = {}
    for line in text.splitlines():
        if not line.strip():
            continue
        match = re.fullmatch(r"([0-9a-fA-F]{64}) [ *](\S+)", line)
        if not match or match[2] in result:
            raise ValueError("Malformed or duplicate checksum")
        result[match[2]] = match[1].lower()
    if set(result) != set(NAMES):
        raise ValueError("Unexpected checksum asset set")
    return result


def normalized(name):
    p = PurePosixPath(name)
    if p.is_absolute() or ".." in p.parts or "\\" in name:
        raise ValueError("Unsafe archive member")
    return p.as_posix()


def validate_unix(path, mac, version=None):
    if mac:
        with zipfile.ZipFile(path) as z:
            members = {}
            for entry in z.infolist():
                name = normalized(entry.filename)
                mode = entry.external_attr >> 16
                kind = stat.S_IFMT(mode)
                if (name.casefold() in members or
                        kind not in (0, stat.S_IFREG, stat.S_IFDIR)):
                    raise ValueError("Unsafe or duplicate macOS ZIP member")
                if not (name == "Clickless.app" or name.startswith("Clickless.app/")
                        or name == "__MACOSX" or name.startswith("__MACOSX/")):
                    raise ValueError("Unexpected macOS ZIP root")
                members[name.casefold()] = entry
            if z.testzip() is not None:
                raise ValueError("Corrupt macOS ZIP")
            required = ("Clickless.app/Contents/Info.plist",
                        "Clickless.app/Contents/MacOS/Clickless",
                        "Clickless.app/Contents/MacOS/clicklessctl",
                        "Clickless.app/Contents/MacOS/clickless-settings")
            for name in required:
                entry = members.get(name.casefold())
                if (not entry or entry.filename != name or entry.is_dir()
                        or entry.file_size == 0):
                    raise ValueError(f"Missing bundle file: {name}")
                if "/MacOS/" in name and not (entry.external_attr >> 16) & 0o111:
                    raise ValueError(f"Non-executable bundle file: {name}")
            info = plistlib.loads(z.read(required[0]))
            if (info.get("CFBundleExecutable") != "Clickless"
                    or info.get("CFBundleIdentifier") != "org.smresponsibilities.clickless"
                    or (version is not None and info.get("CFBundleShortVersionString") != version)):
                raise ValueError("Unexpected bundle metadata")
    else:
        with tarfile.open(path, "r:gz") as t:
            members = {}
            for member in t:
                name = normalized(member.name)
                if name in members or not (member.isfile() or member.isdir()):
                    raise ValueError("Unsafe or duplicate Linux tar member")
                members[name] = member
            for name in ("README.md", "LICENSE-MIT", "LICENSE-APACHE", "clickless.desktop"):
                member = members.get(name)
                if not member or not member.isfile() or not member.size:
                    raise ValueError(f"Missing Linux package file: {name}")
            if not any(n.startswith("icons/hicolor/") and n.endswith("/apps/clickless.png") and v.isfile() for n, v in members.items()):
                raise ValueError("Missing Linux desktop icon")
            for name in BIN:
                member = members.get(name)
                if not member or not member.isfile() or not member.mode & 0o111 or not member.size:
                    raise ValueError(f"Missing executable: {name}")


def audit_linux_archive(path, root):
    from audit_linux_abi import inspect
    root.mkdir()
    with tarfile.open(path, "r:gz") as archive:
        members = {normalized(m.name): m for m in archive.getmembers()}
        for name in BIN:
            member = members[name]
            with archive.extractfile(member) as source:
                target = root / name
                target.write_bytes(source.read())
            inspect(target)


def render(version, hashes):
    if not STABLE.fullmatch("v" + version) or set(hashes) != set(NAMES):
        raise ValueError("Invalid package version or hash set")
    if any(not re.fullmatch(r"[0-9a-f]{64}", h) or h == "0"*64 for h in hashes.values()):
        raise ValueError("Invalid hash")
    base = f"https://github.com/{REPO}/releases/download/v{version}/"
    scoop = {
        "version": version,
        "description": "Keyboard-driven pointer control with screen grids and Vim-style movement.",
        "homepage": HOME,
        "license": "MIT|Apache-2.0",
        "architecture": {"64bit": {"url": base + NAMES[0], "hash": hashes[NAMES[0]]}},
        "bin": [n + ".exe" for n in BIN],
        "shortcuts": [["clickless.exe", "Clickless"], ["clickless-settings.exe", "Clickless Settings"]],
        "notes": "Requires Microsoft Visual C++ x64 Redistributable and Windows App Runtime 2. Install these before launch if missing."
    }
    cask = f'''cask "clickless" do
  version "{version}"
  sha256 "{hashes[NAMES[2]]}"

  url "https://github.com/{REPO}/releases/download/v#{{version}}/{NAMES[2]}"
  name "Clickless"
  desc "Keyboard-driven pointer controller"
  homepage "{HOME}"

  depends_on macos: ">= :big_sur"

  app "Clickless.app"
  binary "#{{appdir}}/Clickless.app/Contents/MacOS/Clickless", target: "clickless"
  binary "#{{appdir}}/Clickless.app/Contents/MacOS/clicklessctl"
  binary "#{{appdir}}/Clickless.app/Contents/MacOS/clickless-settings"

  caveats "Ad-hoc signed, not notarized. Requires macOS Accessibility permission."
end
'''
    formula = f'''class ClicklessLinux < Formula
  desc "Keyboard-driven pointer controller (experimental X11 backend)"
  homepage "{HOME}"
  url "{base + NAMES[1]}"
  version "{version}"
  sha256 "{hashes[NAMES[1]]}"
  license any_of: ["MIT", "Apache-2.0"]

  depends_on :linux
  depends_on arch: :x86_64

  def install
    bin.install "clickless", "clicklessctl", "clickless-settings"
    (share/"applications").install "clickless.desktop"
    (share/"icons").install "icons/hicolor"
  end

  test do
    assert_match "clickless {version}", shell_output("#{{bin}}/clicklessctl --version")
  end

  def caveats
    "Requires a compatible X11 session, system libraries and input-device permissions."
  end
end
'''
    return {"scoop/bucket/clickless.json": json.dumps(scoop, indent=2) + "\n",
            "homebrew/Casks/clickless.rb": cask,
            "homebrew/Formula/clickless-linux.rb": formula}


def list_releases():
    # Authenticated GitHub API calls avoid shared hosted-runner rate limits.
    # Never attach the token to archive or crates.io requests.
    if os.environ.get("GH_TOKEN"):
        pages = json.loads(subprocess.check_output(
            ["gh", "api", "--paginate", "--slurp", f"repos/{REPO}/releases?per_page=100"],
            timeout=120))
        if not isinstance(pages, list) or any(not isinstance(p, list) for p in pages):
            raise ValueError("Invalid GitHub release pages")
        return [r for page in pages for r in page]
    result = []
    for page in range(1, 101):
        batch = json.loads(read_url(f"{API}/releases?per_page=100&page={page}"))
        if not isinstance(batch, list):
            raise ValueError("Invalid release list")
        result.extend(batch)
        if len(batch) < 100:
            return result
    raise ValueError("Release pagination limit reached")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--version")
    p.add_argument("--audit-linux", action="store_true", help="Enforce Ubuntu 24.04 ELF ABI before generating candidates")
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args()
    if a.out.exists() or a.out.is_symlink():
        p.error("Output directory already exists; refuse stale candidates")
    releases = [r for r in list_releases() if stable(r)]
    if a.version:
        if not STABLE.fullmatch("v" + a.version):
            p.error("Invalid stable version")
        releases = [r for r in releases if r["tag_name"] == "v" + a.version]
        if not releases:
            raise SystemExit("Requested public stable release not found")
    if not releases:
        print("No public stable release; no package files generated")
        return
    release = max(releases, key=lambda r: tuple(map(int, r["tag_name"][1:].split("."))))
    version = release["tag_name"][1:]
    selected = assets(release)
    sum_data = read_url(selected["SHA256SUMS.txt"]["browser_download_url"])
    verify_bytes(sum_data, selected["SHA256SUMS.txt"])
    sums = parse_sums(sum_data.decode())
    with TemporaryDirectory() as tmp:
        for name in NAMES:
            asset = selected[name]
            data = read_url(asset["browser_download_url"])
            if verify_bytes(data, asset) != sums[name]:
                raise ValueError("Published checksum mismatch")
            path = Path(tmp) / name
            path.write_bytes(data)
            if name == NAMES[0]:
                verify_archive(path, sum_data.decode(), asset)
            else:
                validate_unix(path, name == NAMES[2], version)
                if name == NAMES[1] and a.audit_linux:
                    audit_linux_archive(path, Path(tmp) / "elf-audit")
    files = render(version, sums)
    # Stage the complete bundle before making any candidates visible.
    a.out.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=a.out.parent) as stage:
        root = Path(stage) / "candidates"
        root.mkdir()
        for name, content in files.items():
            path = root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content, encoding="utf-8", newline="\n")
        (root / "version.txt").write_text(version + "\n", encoding="utf-8")
        evidence = {"version": version, "tag": release["tag_name"],
                    "assets": {n: {"sha256": sums[n], "size": selected[n]["size"],
                                   "url": selected[n]["browser_download_url"]} for n in NAMES},
                    "candidate_sha256": {n: hashlib.sha256((root / n).read_bytes()).hexdigest()
                                         for n in sorted(files)}}
        (root / "provenance.json").write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        if a.out.exists() or a.out.is_symlink():
            raise ValueError("Output appeared during preparation")
        root.rename(a.out)
    print(f"Prepared {len(files)} verified candidates for {version}; not published")


if __name__ == "__main__":
    main()
