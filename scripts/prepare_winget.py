"""Generate WinGet submission files only from a published, verified release.

Usage: python scripts/prepare_winget.py 0.1.3 --out winget-out
No GitHub writes, no release creation, no fabricated checksums.
"""
import argparse
import hashlib
import json
import re
import struct
import urllib.request
import zipfile
from pathlib import Path

REPO = "smresponsibilities/clickless"
PACKAGE = "smresponsibilities.clickless"
ARCHIVE = "Clickless-windows-x64.zip"
EXES = ("clickless.exe", "clicklessctl.exe", "clickless-settings.exe")
SCHEMA = "1.28.0"
SCHEMA_TYPES = {".installer.yaml": "installer", ".locale.en-US.yaml": "defaultLocale", ".yaml": "version"}
SCHEMA_REF = "794d29b57265de6508aae1fefb41839b7e7a1006"
VC = "Microsoft.VCRedist.2015+.x64"
APP_RUNTIME = "Microsoft.WindowsAppRuntime.2"


def read_url(url):
    request = urllib.request.Request(url, headers={"User-Agent": "Clickless-WinGet-preflight"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return response.read()


def verify_release(release, version):
    if release.get("tag_name") != "v" + version or release.get("draft") or release.get("prerelease"):
        raise ValueError("Expected the matching published stable release")
    if not release.get("published_at"):
        raise ValueError("Release has not been published")
    base = f"https://github.com/{REPO}/releases/download/v{version}/"
    assets = {}
    for name in (ARCHIVE, "SHA256SUMS.txt"):
        matches = [a for a in release.get("assets", []) if a["name"] == name]
        if len(matches) != 1 or matches[0].get("browser_download_url") != base + name:
            raise ValueError(f"Missing or unexpected release asset: {name}")
        assets[name] = matches[0]
    return assets


def verify_archive(path, sums, asset):
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    matches = [line.split() for line in sums.splitlines() if line.split() and line.split()[-1].lstrip("*") == ARCHIVE]
    if len(matches) != 1 or len(matches[0]) != 2 or matches[0][0].lower() != digest:
        raise ValueError("Windows ZIP does not match published SHA256SUMS")
    api_digest = asset.get("digest")
    if api_digest != "sha256:" + digest:
        raise ValueError("GitHub release asset digest mismatch")
    if path.stat().st_size != asset.get("size"):
        raise ValueError("GitHub release asset size mismatch")
    with zipfile.ZipFile(path) as archive:
        names = archive.namelist()
        if len(names) != len(set(n.casefold() for n in names)):
            raise ValueError("Case-insensitive duplicate archive paths")
        if set(names) != set(EXES) | {"README.md", "LICENSE-MIT", "LICENSE-APACHE"}:
            raise ValueError("Unexpected Windows portable ZIP layout")
        if archive.testzip() is not None:
            raise ValueError("ZIP CRC failure")
        for name in EXES:
            data = archive.read(name)
            if len(data) < 64 or data[:2] != b"MZ":
                raise ValueError(f"{name}: not a PE executable")
            offset = struct.unpack_from("<I", data, 60)[0]
            if offset + 26 > len(data) or data[offset:offset+4] != b"PE\x00\x00":
                raise ValueError(f"{name}: invalid PE header")
            if struct.unpack_from("<H", data, offset+4)[0] != 0x8664 or struct.unpack_from("<H", data, offset+24)[0] != 0x20B:
                raise ValueError(f"{name}: not AMD64 PE32+")
    return digest.upper()


def manifests(version, release_date, url, digest):
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise ValueError("Invalid version")
    if not re.fullmatch(r"[0-9A-F]{64}", digest):
        raise ValueError("Invalid verified SHA256")
    common = f"PackageIdentifier: {PACKAGE}\nPackageVersion: {version}\n"
    def header(kind):
        return f"# yaml-language-server: $schema=https://aka.ms/winget-manifest.{kind}.{SCHEMA}.schema.json\n\n" + common
    def footer(kind):
        return f"ManifestType: {kind}\nManifestVersion: {SCHEMA}\n"
    installer = header("installer") + f"ReleaseDate: {release_date}\nInstallers:\n  - Architecture: x64\n    InstallerType: zip\n    NestedInstallerType: portable\n    NestedInstallerFiles:\n"
    for name in EXES:
        installer += f"      - RelativeFilePath: {name}\n        PortableCommandAlias: {name[:-4]}\n"
    installer += f"    Dependencies:\n      PackageDependencies:\n        - PackageIdentifier: {VC}\n        - PackageIdentifier: {APP_RUNTIME}\n    InstallerUrl: {url}\n    InstallerSha256: {digest}\n" + footer("installer")
    locale = header("defaultLocale") + (
        "PackageLocale: en-US\nPublisher: Shivam Mahajan\n"
        "PublisherUrl: https://shivammahajan.com/\n"
        f"PublisherSupportUrl: https://github.com/{REPO}/issues\n"
        "Author: Shivam Mahajan\nPackageName: Clickless\n"
        "PackageUrl: https://shivammahajan.com/projects/clickless/\n"
        "License: MIT OR Apache-2.0\n"
        f"LicenseUrl: https://github.com/{REPO}/blob/v{version}/LICENSE-MIT\n"
        "ShortDescription: Keyboard-driven pointer navigation for Windows.\n"
        "Description: Control the mouse pointer with keyboard grids and Vim-style movement.\n"
        "Tags:\n  - accessibility\n  - keyboard\n  - mouse\n  - productivity\n"
        f"ReleaseNotesUrl: https://github.com/{REPO}/releases/tag/v{version}\n"
    ) + footer("defaultLocale")
    return {f"{PACKAGE}.installer.yaml": installer,
            f"{PACKAGE}.locale.en-US.yaml": locale,
            f"{PACKAGE}.yaml": header("version") + "DefaultLocale: en-US\n" + footer("version")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    version = args.version
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        parser.error("Use a stable numeric version")
    release = json.loads(read_url(f"https://api.github.com/repos/{REPO}/releases/tags/v{version}"))
    assets = verify_release(release, version)
    args.out.mkdir(parents=True, exist_ok=False)
    archive = args.out / ARCHIVE
    archive.write_bytes(read_url(assets[ARCHIVE]["browser_download_url"]))
    sums = read_url(assets["SHA256SUMS.txt"]["browser_download_url"]).decode("utf-8")
    digest = verify_archive(archive, sums, assets[ARCHIVE])
    directory = args.out / "manifests" / "s" / "smresponsibilities" / "clickless" / version
    directory.mkdir(parents=True)
    for name, content in manifests(version, release["published_at"][:10], assets[ARCHIVE]["browser_download_url"], digest).items():
        (directory / name).write_text(content, encoding="utf-8")
    print(f"Verified release archive SHA256: {digest}")
    print(f"Manifest directory: {directory}")


if __name__ == "__main__":
    main()
