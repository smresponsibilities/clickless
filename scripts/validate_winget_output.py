"""Strictly classify WinGet's validation result, including a documented legacy-client warning."""
import re

from prepare_winget import PACKAGE, SCHEMA_TYPES

# Microsoft APPINSTALLER_CLI_ERROR_MANIFEST_VALIDATION_WARNING.
# https://github.com/microsoft/winget-cli/blob/794d29b57265de6508aae1fefb41839b7e7a1006/doc/windows/package-manager/winget/returnCodes.md
WARNING_HRESULT = 0x8A150028


def accept_validation(code, output, client):
    lines = [line.strip() for line in output.splitlines() if line.strip()]
    if code == 0:
        if any("Manifest Warning:" in line or "Manifest Error:" in line for line in lines):
            raise ValueError("Unexpected warning or error with success exit status")
        return
    # Narrow compatibility exception: only the exact observed legacy client and
    # precisely one schema-header warning for each of the three validated files.
    if client.strip() != "v1.11.510" or code not in (WARNING_HRESULT, WARNING_HRESULT - (1 << 32)):
        raise ValueError(f"WinGet validation failed: {client}, exit {code}")
    if len(lines) != 4 or lines[0] != "Manifest validation succeeded with warnings.":
        raise ValueError("Unexpected WinGet validation result")
    seen = set()
    for line in lines[1:]:
        match = re.fullmatch(r"Manifest Warning: The schema header URL does not match the expected pattern\. Value: # yaml-language-server: \$schema=https://aka\.ms/winget-manifest\.(installer|defaultLocale|version)\.1\.28\.0\.schema\.json Line: 1, Column: 25 File: (.+)", line)
        if not match:
            raise ValueError("Unexpected WinGet warning")
        kind, filename = match.groups()
        expected = {v: PACKAGE + k for k, v in SCHEMA_TYPES.items()}
        if filename != expected[kind] or filename in seen:
            raise ValueError("Unexpected or duplicate warning filename")
        seen.add(filename)
    if len(seen) != 3:
        raise ValueError("Incomplete warning evidence")
    print("Only the exact legacy-client schema-header warnings were accepted after independent official schema validation.")


if __name__ == "__main__":
    import argparse
    from pathlib import Path
    parser = argparse.ArgumentParser()
    parser.add_argument("code", type=int)
    parser.add_argument("output", type=Path)
    parser.add_argument("client")
    args = parser.parse_args()
    accept_validation(args.code, args.output.read_text(encoding="utf-8-sig"), args.client)
