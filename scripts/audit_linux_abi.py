"""Inspect actual ELF binaries; enforce Ubuntu 24.04's glibc ceiling.

This is a static ABI check, not certification of all runtime libraries.
"""
import re
import subprocess
import sys
from pathlib import Path

MAX_GLIBC = (2, 39)


def inspect(path):
    result = subprocess.run(
        ["readelf", "-W", "-h", "-l", "-d", "--version-info", str(path)],
        check=True, capture_output=True, text=True,
        env={"PATH": "/usr/bin:/bin", "LC_ALL": "C"},
    ).stdout
    print(f"=== {path.name} ===\n{result}", flush=True)
    if not re.search(r"Machine:\s+Advanced Micro Devices X86-64", result):
        raise ValueError(f"{path}: wrong ELF architecture")
    if not re.search(r"Class:\s+ELF64", result):
        raise ValueError(f"{path}: wrong ELF class")
    if "Requesting program interpreter: /lib64/ld-linux-x86-64.so.2]" not in result:
        raise ValueError(f"{path}: unexpected interpreter")
    if re.search(r"\((?:RPATH|RUNPATH)\)", result):
        raise ValueError(f"{path}: unexpected embedded library search path")
    if re.search(r"Name: GLIBC_PRIVATE\b", result):
        raise ValueError(f"{path}: private glibc ABI")
    versions = [tuple(map(int, version.split("."))) for version in
                re.findall(r"Name: GLIBC_([0-9]+(?:\.[0-9]+)+)\b", result)]
    if not versions:
        raise ValueError(f"{path}: no glibc requirements found")
    if max(versions) > MAX_GLIBC:
        raise ValueError(f"{path}: glibc {max(versions)} exceeds {MAX_GLIBC}")
    print(f"{path.name}: maximum glibc symbol version {max(versions)}")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit("Expected exactly three packaged executable paths")
    for name in sys.argv[1:]:
        inspect(Path(name))
