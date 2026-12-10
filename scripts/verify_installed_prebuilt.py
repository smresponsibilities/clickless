#!/usr/bin/env python3
"""Compare installed executable bytes with a verified immutable release archive."""
import argparse
import hashlib
import json
import tarfile
import zipfile
from pathlib import Path
from prepare_winget import read_url, verify_release, verify_archive
from prepare_distribution import assets, parse_sums, verify_bytes, validate_unix

NAMES = ("clickless", "clicklessctl", "clickless-settings")


def verify(version, kind, directory):
    release = json.loads(read_url(f"https://api.github.com/repos/smresponsibilities/clickless/releases/tags/v{version}"))
    selected = assets(release)
    name = "Clickless-windows-x64.zip" if kind == "windows" else "Clickless-linux-x64.tar.gz"
    data = read_url(selected[name]["browser_download_url"])
    sums = read_url(selected["SHA256SUMS.txt"]["browser_download_url"])
    verify_bytes(sums, selected["SHA256SUMS.txt"])
    if verify_bytes(data, selected[name]) != parse_sums(sums.decode())[name]:
        raise ValueError("Published archive checksum mismatch")
    import tempfile
    with tempfile.TemporaryDirectory() as tmp:
        archive = Path(tmp) / name
        archive.write_bytes(data)
        if kind == "windows":
            verify_archive(archive, sums.decode(), selected[name])
            with zipfile.ZipFile(archive) as z:
                expected = {n + ".exe": z.read(n + ".exe") for n in NAMES}
        else:
            validate_unix(archive, False, version)
            with tarfile.open(archive, "r:gz") as t:
                expected = {}
                for n in NAMES:
                    matches = [m for m in t.getmembers() if m.name.removeprefix("./") == n and m.isfile()]
                    if len(matches) != 1:
                        raise ValueError(f"Missing/duplicate {n}")
                    expected[n] = t.extractfile(matches[0]).read()
        hashes = {}
        for n, content in expected.items():
            actual = (directory / n).read_bytes()
            if actual != content:
                raise ValueError(f"Installed binary mismatch: {n}")
            hashes[n] = hashlib.sha256(actual).hexdigest()
    return hashes


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("version")
    p.add_argument("kind", choices=["windows", "linux"])
    p.add_argument("directory", type=Path)
    args = p.parse_args()
    print(json.dumps(verify(args.version, args.kind, args.directory), indent=2))
