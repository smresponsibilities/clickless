"""Fail closed on undeclared PE imports in the actual Windows release ZIP.

Static analysis is not a substitute for a clean Windows runtime test.
Run with Python 3.12 and pefile==2024.8.26.
"""
import argparse
import hashlib
import json
import re
import sys
import zipfile
from pathlib import Path, PurePosixPath

import pefile

EXES = {"clickless.exe", "clicklessctl.exe", "clickless-settings.exe"}

# Explicit Windows OS components, never inferred from a developer runner's PATH.
SYSTEM = set("""
advapi32 bcrypt bcryptprimitives cabinet cfgmgr32 clbcatq combase comctl32
comdlg32 crypt32 cryptbase cryptsp cryptui d2d1 d3d11 d3d12 d3d9 dcomp dbghelp
dnsapi dsound dwmapi dwrite dxgi dxva2 gdi32 gdi32full gdiplus hid icuuc icuin icu imm32 iphlpapi
kernel32 kernelbase ksuser mf mfplat mfreadwrite mfuuid mmdevapi mpr msimg32
msvcrt mswsock ncrypt netapi32 normaliz ntdll ole32 oleacc oleaut32 opengl32
powrprof profapi propsys psapi rasapi32 rpcrt4 secur32 setupapi shell32
shcore shlwapi sspicli uiautomationcore ucrtbase urlmon user32 userenv usp10 uxtheme version
winhttp wininet winmm winspool wintrust ws2_32 wtsapi32 avrt
""".split())
VC = re.compile(r"(?:vcruntime140(?:_1|_threads)?|msvcp140(?:_1|_2|_atomic_wait|_codecvt_ids)?|concrt140|vcomp140)\.dll\Z")


def classify(name, bundled):
    name = name.lower()
    if name in bundled:
        return "bundled"
    if VC.fullmatch(name):
        return "Microsoft.VCRedist.2015+.x64"
    if name == "winspool.drv" or (name.endswith(".dll") and (name[:-4] in SYSTEM or
            name.startswith(("api-ms-win-", "ext-ms-win-")))):
        return "Windows OS"
    raise ValueError(f"Unclassified import: {name}")


def inspect_pe(data):
    pe = pefile.PE(data=data, fast_load=True)
    try:
        if pe.FILE_HEADER.Machine != 0x8664 or pe.OPTIONAL_HEADER.Magic != 0x20B:
            raise ValueError("Not an AMD64 PE32+ binary")
        directories = [(1, "DIRECTORY_ENTRY_IMPORT"), (13, "DIRECTORY_ENTRY_DELAY_IMPORT")]
        pe.parse_data_directories(directories=[idx for idx, _ in directories])
        result = {}
        for idx, attr in directories:
            table = getattr(pe, attr, [])
            header = pe.OPTIONAL_HEADER.DATA_DIRECTORY[idx]
            if header.VirtualAddress and not table:
                raise ValueError(f"Nonempty directory {attr} could not be parsed")
            result[attr] = sorted({entry.dll.decode("ascii").lower() for entry in table})
        return result
    finally:
        pe.close()


def audit(archive, checksum, prerequisite):
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    expected = checksum.read_text(encoding="ascii").split()[0].lower()
    if not re.fullmatch(r"[0-9a-f]{64}", expected) or digest != expected:
        raise ValueError("ZIP checksum mismatch")
    with zipfile.ZipFile(archive) as z:
        names = {}
        for item in z.infolist():
            p = PurePosixPath(item.filename)
            if p.is_absolute() or ".." in p.parts or "\\" in item.filename or ":" in item.filename:
                raise ValueError(f"Unsafe archive path: {item.filename}")
            key = str(p).lower()
            if key in names:
                raise ValueError(f"Duplicate case-insensitive archive path: {key}")
            names[key] = item
        required = EXES | {"readme.md", "license-mit", "license-apache"}
        if required - names.keys():
            raise ValueError(f"Missing archive members: {sorted(required - names.keys())}")
        if z.testzip() is not None:
            raise ValueError("ZIP CRC check failed")
        native = {k: v for k,v in names.items() if k.endswith((".exe", ".dll")) and not v.is_dir()}
        if {k for k in native if k.endswith(".exe")} != EXES:
            raise ValueError("Unexpected executable layout")
        # Only app-local DLLs are supported; subdirectory loading must be explicitly designed.
        if any("/" in k for k in native):
            raise ValueError("Unexpected nested native library")
        bundled = {k for k in native if k.endswith(".dll")}
        if any(VC.fullmatch(k) or k[:-4] in SYSTEM for k in bundled):
            raise ValueError("Unexpected bundled system/VC DLL; review redistribution and loader policy")
        reports = {}
        unknown = []
        for k, item in sorted(native.items()):
            tables = inspect_pe(z.read(item))
            resolved = {}
            for dll in sorted(set(sum(tables.values(), []))):
                try:
                    resolved[dll] = classify(dll, bundled)
                except ValueError:
                    unknown.append(f"{k}: {dll}")
                    resolved[dll] = "UNCLASSIFIED"
            if not resolved and k.endswith(".exe"):
                raise ValueError(f"No imports found in {k}")
            reports[k] = {"tables": tables, "dependencies": resolved}
        if unknown:
            print(json.dumps(reports, indent=2), file=sys.stderr)
            raise ValueError("Unclassified imports:\n" + "\n".join(unknown))
        dependencies = {v for report in reports.values() for v in report["dependencies"].values()}
        if "Microsoft.VCRedist.2015+.x64" in dependencies and not prerequisite:
            raise ValueError("VC runtime imported without a declared prerequisite")
        return {"archive": archive.name, "sha256": digest, "binaries": reports,
                "vc_runtime_required": "Microsoft.VCRedist.2015+.x64" in dependencies}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("checksum", type=Path)
    parser.add_argument("--prerequisites-doc", type=Path, required=True)
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    prerequisite = "Microsoft.VCRedist.2015+.x64" in args.prerequisites_doc.read_text(encoding="utf-8")
    report = audit(args.archive, args.checksum, prerequisite)
    args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, pefile.PEFormatError, zipfile.BadZipFile) as exc:
        sys.exit(str(exc))
