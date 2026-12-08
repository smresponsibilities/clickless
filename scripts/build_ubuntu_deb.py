#!/usr/bin/env python3
"""Create an Ubuntu 24.04 amd64 package from the exact verified Linux archive."""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
import zipfile
from pathlib import Path
from audit_linux_abi import inspect

APP = "clickless"
REPO = "smresponsibilities/clickless"
SOURCE = "db5c5d728f9da056509489a9d14bc6f70bba01ea"
RUN = 48071941313
ARTIFACT = 16173977269
ARTIFACT_SHA256 = "6a51c46521a277ec4d04d4e62a5524bf67aa1fe09a60d63e660624535a0307a3"
ARCHIVE = "Clickless-linux-x64.tar.gz"
NAMES = ("clickless", "clicklessctl", "clickless-settings")

def api(endpoint):
    return subprocess.check_output(["gh", "api", endpoint], timeout=180)

def fetch(out):
    run = json.loads(api(f"repos/{REPO}/actions/runs/{RUN}"))
    if run["head_sha"] != SOURCE or run["status"] != "completed" or run["conclusion"] != "success" or run["head_repository"]["full_name"] != REPO:
        raise ValueError("Unexpected source CI run")
    meta = json.loads(api(f"repos/{REPO}/actions/artifacts/{ARTIFACT}"))
    if meta["expired"] or meta["workflow_run"]["id"] != RUN or meta["workflow_run"]["head_sha"] != SOURCE or meta["digest"] != "sha256:" + ARTIFACT_SHA256:
        raise ValueError("Unexpected source artifact")
    raw = api(f"repos/{REPO}/actions/artifacts/{ARTIFACT}/zip")
    if len(raw) != meta["size_in_bytes"] or hashlib.sha256(raw).hexdigest() != ARTIFACT_SHA256:
        raise ValueError("Artifact integrity mismatch")
    outer = out / "source.zip"
    outer.write_bytes(raw)
    with zipfile.ZipFile(outer) as z:
        names = [i.filename for i in z.infolist() if not i.is_dir()]
        if names.count(ARCHIVE) != 1 or any(n not in (ARCHIVE, ARCHIVE + ".sha256") for n in names):
            raise ValueError("Unexpected artifact file set")
        data = z.read(ARCHIVE)
        sha = hashlib.sha256(data).hexdigest()
        if ARCHIVE + ".sha256" in names and z.read(ARCHIVE + ".sha256").decode().split() != [sha, ARCHIVE]:
            raise ValueError("Inner checksum mismatch")
    path = out / ARCHIVE
    path.write_bytes(data)
    return path, sha

def extract(path, dest):
    dest.mkdir()
    with tarfile.open(path, "r:gz") as t:
        seen = set()
        for m in t.getmembers():
            p = Path(m.name)
            if p.is_absolute() or ".." in p.parts or "\\" in m.name or not (m.isfile() or m.isdir()):
                raise ValueError("Unsafe archive entry")
            if p in seen:
                raise ValueError("Duplicate archive entry")
            seen.add(p)
        t.extractall(dest, filter="data")
    return dest if APP == "clickless" else dest / "diypets-x86_64-unknown-linux-gnu"

def copy_file(source, target, mode):
    if not source.is_file() or source.is_symlink():
        raise ValueError(f"Missing regular file: {source}")
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, target)
    target.chmod(mode)

def build(out):
    subprocess.run(["git", "merge-base", "--is-ancestor", SOURCE, "HEAD"], check=True)
    inputs = ["Cargo.toml", "Cargo.lock", "crates", "configs"] if APP == "clickless" else ["Cargo.toml", "Cargo.lock", "src", "assets", "build.rs"]
    subprocess.run(["git", "diff", "--exit-code", SOURCE, "HEAD", "--", *inputs], check=True)
    manifest = tomllib.loads(Path("Cargo.toml").read_text())
    version = (manifest["workspace"]["package"] if APP == "clickless" else manifest["package"])["version"]
    if not re.fullmatch(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)", version):
        raise ValueError("Invalid version")
    out.mkdir(parents=True, exist_ok=False)
    out = out.resolve()
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        archive, sha = fetch(work)
        src = extract(archive, work/"extract")
        for n in NAMES:
            inspect(src/n)
        root = work/"package"
        bin_dir = root/("usr/bin" if APP == "clickless" else "usr/lib/diypets")
        for n in NAMES:
            copy_file(src/n, bin_dir/n, 0o755)
        doc = root/f"usr/share/doc/{APP}"
        for n in ("README.md", "LICENSE-MIT", "LICENSE-APACHE"):
            copy_file(src/n, doc/n, 0o644)
        if APP == "clickless":
            copy_file(src/"clickless.desktop", root/"usr/share/applications/clickless.desktop", 0o644)
            icons = list((src/"icons/hicolor").glob("*/apps/clickless.png"))
            if not icons:
                raise ValueError("Missing release icons")
            for icon in icons:
                copy_file(icon, root/"usr/share"/icon.relative_to(src), 0o644)
        else:
            for name in ("assets", "catalog_icons"):
                if not (src/name).is_dir():
                    raise ValueError("Missing bundled assets")
                shutil.copytree(src/name, bin_dir/name)
            for n in ("catalog.json", "CREDITS.md"):
                copy_file(src/n, bin_dir/n, 0o644)
            (root/"usr/bin").mkdir(parents=True)
            for n in NAMES:
                (root/"usr/bin"/n).symlink_to(f"../lib/diypets/{n}")
            for n,title in zip(NAMES, ("DIYPets", "DIYPets Settings", "DIYPets Studio")):
                desktop = root/f"usr/share/applications/{n}.desktop"
                desktop.parent.mkdir(parents=True, exist_ok=True)
                desktop.write_text(f"[Desktop Entry]\nType=Application\nName={title}\nExec={n}\nTerminal=false\nCategories=Utility;\n")
        # Derive shared-library version dependencies from every shipped ELF.
        debian = work/"debian"
        debian.mkdir()
        (debian/"control").write_text(f"Source: {APP}\nSection: utils\nPriority: optional\nMaintainer: Shivam Mahajan <sm.responsibilities@gmail.com>\n\nPackage: {APP}\nArchitecture: amd64\nDescription: {APP} desktop application\n")
        result = subprocess.check_output(["dpkg-shlibdeps", "-O", *[f"-e{bin_dir/n}" for n in NAMES]], cwd=work, text=True)
        matches = [l.removeprefix("shlibs:Depends=") for l in result.splitlines() if l.startswith("shlibs:Depends=")]
        if len(matches) != 1 or not matches[0]:
            raise ValueError("Missing shared library dependency calculation")
        # Runtime-loaded libraries are not necessarily in ELF DT_NEEDED.
        extra = "libxkbcommon-x11-0, libgl1-mesa-dri, libegl1" + (", mesa-vulkan-drivers" if APP == "clickless" else "")
        control = root/"DEBIAN"
        control.mkdir()
        (control/"control").write_text(
            f"Package: {APP}\nVersion: {version}-1\nArchitecture: amd64\nSection: utils\nPriority: optional\n"
            f"Maintainer: Shivam Mahajan <sm.responsibilities@gmail.com>\nDepends: {matches[0]}, {extra}\n"
            f"Homepage: https://github.com/{REPO}\nDescription: {APP} desktop application\n"
            " Upstream prebuilt release candidate for Ubuntu 24.04 x86-64.\n")
        # No privileged maintainer scripts, input permission changes, or autostart.
        package = out/f"{APP}_{version}-1_amd64.deb"
        subprocess.run(["dpkg-deb", "--root-owner-group", "--build", str(root), str(package)], check=True)
        subprocess.run(["dpkg-deb", "--info", str(package)], check=True)
        evidence = {"source_run": RUN, "source_sha": SOURCE, "artifact": ARTIFACT, "archive_sha256": sha,
                    "package_sha256": hashlib.sha256(package.read_bytes()).hexdigest(), "version": version,
                    "depends": matches[0] + ", " + extra, "target": "ubuntu-24.04-amd64", "publication": False}
        (out/"source-evidence.json").write_text(json.dumps(evidence, indent=2)+"\n")

if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--out", type=Path, required=True)
    build(p.parse_args().out)
