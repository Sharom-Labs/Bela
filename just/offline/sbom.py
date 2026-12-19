# /// script
# requires-python = ">=3.12"
# ///
"""Generate a deterministic CycloneDX 1.6 inventory from local lockfiles."""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
import tomllib
from pathlib import Path
from urllib.parse import quote

ROOT = Path(__file__).resolve().parents[2]


def property_(name, value):
    return {"name": f"sympy_bela:lock:{name}", "value": value}


def compact(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def inventory(root):
    components = []
    provenance = []
    for filename, ecosystem in (("Cargo.lock", "cargo"), ("uv.lock", "pypi")):
        data = (root / filename).read_bytes()
        provenance.append(
            property_(f"{filename}:sha256", hashlib.sha256(data).hexdigest())
        )
        for entry in tomllib.loads(data.decode("utf-8"))["package"]:
            name, version = entry["name"], entry.get("version")
            purl = f"pkg:{ecosystem}/{quote(name, safe='')}"
            if version is not None:
                purl += f"@{quote(version, safe='')}"
            source = compact(entry.get("source", "workspace"))
            # Separate differently sourced copies of the same package/version.
            ref = f"{purl}#{hashlib.sha256(source.encode()).hexdigest()}"
            component = {
                "bom-ref": ref,
                "type": "library",
                "name": name,
                "purl": purl,
                "properties": [
                    property_("file", filename),
                    property_("source", source),
                ],
            }
            if version is not None:
                component["version"] = version
            if "checksum" in entry:
                component["hashes"] = [{"alg": "SHA-256", "content": entry["checksum"]}]
            # Preserve lockfile edges/markers and artifact checksums as source
            # data, not as claims about the installed binaries or a single OS.
            for field in (
                "dependencies",
                "dev-dependencies",
                "optional-dependencies",
                "resolution-markers",
                "sdist",
                "wheels",
            ):
                if field in entry:
                    component["properties"].append(
                        property_(field, compact(entry[field]))
                    )
            components.append(component)
    return {
        "$schema": "http://cyclonedx.org/schema/bom-1.6.schema.json",
        "bomFormat": "CycloneDX",
        "specVersion": "1.6",
        "version": 1,
        "metadata": {"properties": provenance},
        "components": sorted(components, key=lambda c: c["bom-ref"]),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, help="write here instead of stdout")
    args = parser.parse_args()
    result = json.dumps(inventory(ROOT), indent=2, sort_keys=True) + "\n"
    if args.output is None:
        sys.stdout.write(result)
    else:
        args.output.write_bytes(result.encode("utf-8"))


if __name__ == "__main__":
    main()
