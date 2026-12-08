"""Validate candidate files against frozen official Microsoft schemas."""
import argparse
import json
from pathlib import Path
import jsonschema
import yaml
from prepare_winget import PACKAGE, SCHEMA, SCHEMA_REF, SCHEMA_TYPES, read_url, manifests


def validate(directory):
    if {p.name for p in directory.iterdir()} != {PACKAGE + suffix for suffix in SCHEMA_TYPES}:
        raise ValueError("Unexpected manifest file set")
    for suffix, kind in SCHEMA_TYPES.items():
        p = directory / (PACKAGE + suffix)
        schema = json.loads(read_url(f"https://raw.githubusercontent.com/microsoft/winget-cli/{SCHEMA_REF}/schemas/JSON/manifests/v{SCHEMA}/manifest.{kind}.{SCHEMA}.json"))
        text = p.read_text(encoding="utf-8")
        if text.splitlines()[0] != "# yaml-language-server: $schema=" + schema["$id"].replace(".defaultlocale.", ".defaultLocale."):
            raise ValueError("Unexpected schema header")
        data = yaml.load(text, Loader=yaml.BaseLoader)
        if data["PackageIdentifier"] != PACKAGE or data["ManifestType"] != kind or data["ManifestVersion"] != SCHEMA:
            raise ValueError("Unexpected package identity")
        jsonschema.Draft7Validator(schema).validate(data)
    print("All three manifests passed frozen official schemas")


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("directory", type=Path)
    p.add_argument("--fixture", action="store_true")
    a = p.parse_args()
    if a.fixture:
        a.directory.mkdir(parents=True, exist_ok=False)
        for name, text in manifests("0.1.3", "2026-12-08",
                "https://github.com/smresponsibilities/clickless/releases/download/v0.1.3/Clickless-windows-x64.zip", "A"*64).items():
            (a.directory / name).write_text(text, encoding="utf-8")
    validate(a.directory)
