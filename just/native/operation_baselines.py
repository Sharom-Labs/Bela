# /// script
# requires-python = ">=3.12"
# ///
"""Check or refresh the diffable default ABI manifest and call budget pins."""

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

ROOT = Path(__file__).resolve().parents[2]


def target():
    path = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    return path if path.is_absolute() else ROOT / path


def load_manifest(binary):
    return json.loads(
        subprocess.check_output([binary, "manifest"], cwd=ROOT, timeout=60)
    )


def schema_binary():
    name = "bela-operation-schema.exe" if os.name == "nt" else "bela-operation-schema"
    return target() / "debug" / name


PINS = ROOT / "tests/py/guards/data/operation-baselines"
BUDGET = ROOT / "bench/native_call_budget.json"

# Keep the original guard records for removed native-only adapter groups.
# They are immutable history, never expected to appear in a live manifest.
RETIRED_GROUPS = {
    "registrations/other/groups/number_recognition.jsonl": "b91ddf3f58961eaec59b7c2a297d54fefdd355c2d7aeb507080d681a6f6cb0d1",
    "registrations/solvers/groups/math_sequence.jsonl": "39e53987ff534bebb2055d1144d47dc8f21f5a4ea1905bd98c1b8f42788bac52",

    "registrations/solvers/groups/parametric_solve.jsonl": "382cf7a713bf5ba72e1a6571a646e76ba5afc7fb853e6fa7897e96a8755ac5d6",
    "registrations/solvers/groups/sequence_guessing.jsonl": "180e52a9066eda29b9bcf214b642b5f82d3ba9278a8078f28975a7f595b4e81e",
    "registrations/simplify/groups/full_simplify.jsonl": "2612244bd3737a672fcf511790814e5f6191839fd5776cdb021e1d4cef0bbdf0",
}


def preserve_retired_groups(files, out):
    for name, expected in RETIRED_GROUPS.items():
        if name in files:
            raise ValueError(f"retired adapter group is registered: {name}")
        path = out / name
        if not path.is_file():
            raise ValueError(f"missing historical adapter guard: {name}")
        data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() != expected:
            raise ValueError(f"historical adapter guard changed: {name}")
        files[name] = data
    return files


def pretty(block):
    return (
        json.dumps(block, ensure_ascii=False, sort_keys=True, indent=2) + "\n"
    ).encode("utf-8")


def registration_pins(shard, rows):
    if not re.fullmatch(r"[a-z_][a-z_0-9-]*", shard):
        raise ValueError(f"invalid registration shard: {shard!r}")
    groups = {}
    installed = []
    for index, row in enumerate(sorted(rows, key=lambda row: row["install_order"])):
        group, slot = row["group"], row["slot"]
        if row["install_order"] != index or not re.fullmatch(
            r"[A-Za-z_][A-Za-z_0-9]*(?:::[A-Za-z_][A-Za-z_0-9]*)*", group
        ):
            raise ValueError(f"invalid {shard} registration: {group}[{slot}]")
        installed.append((group, slot))
        groups.setdefault(group, []).append(
            {k: v for k, v in row.items() if k != "install_order"}
        )

    # The native loader installs the handwritten legacy groups first and
    # discovered modules in lexical module order, then each group's slots.
    # Pin only the part of that order not implied by stable coordinates.
    legacy = [g for g in groups if re.fullmatch(r"\w+::GROUP_[0-9]+", g, re.ASCII)]
    discovered = sorted(groups.keys() - set(legacy))
    expected = [
        (group, slot)
        for group in [*legacy, *discovered]
        for slot in sorted({row["slot"] for row in groups[group]})
    ]
    if installed != expected:
        raise ValueError(f"{shard}: invalid registration installation order")

    root = f"registrations/{shard}"
    files = {f"{root}/legacy-group-order.json": pretty(legacy)}
    for group, entries in groups.items():
        path = group.replace("::", "/")
        files[f"{root}/groups/{path}.jsonl"] = "".join(
            json.dumps(row, ensure_ascii=False, sort_keys=True) + "\n"
            for row in entries
        ).encode("utf-8")
    return files


def snapshot(manifest):
    files = {"call-budget.json": BUDGET.read_bytes()}
    # The operation ABI manifest orders these rows by ID, not install order.
    # Store each in its own file so even neighboring additions do not collide.
    ids = [row["id"] for row in manifest["operations"]]
    if ids != sorted(set(ids)):
        raise ValueError("default manifest operation IDs must be unique and sorted")
    for row in manifest["operations"]:
        op = row["id"]
        if not re.fullmatch(r"[a-zA-Z_][\w]*(?:\.[a-zA-Z_][\w]*)+", op, re.ASCII):
            raise ValueError(f"invalid manifest operation ID: {op!r}")
        files[f"operations/{op}.json"] = pretty(row)
    for shard, rows in manifest["registrations"].items():
        files.update(registration_pins(shard, rows))
    files["manifest-metadata.json"] = pretty(
        {k: v for k, v in manifest.items() if k not in {"operations", "registrations"}}
    )
    return files


def sync(files, out=PINS, *, check):
    existing = {p.relative_to(out).as_posix() for p in out.rglob("*") if p.is_file()}
    stale = sorted(existing - files.keys())
    changed = sorted(
        name
        for name, content in files.items()
        if name not in existing or (out / name).read_bytes() != content
    )
    if check:
        if stale or changed:
            raise ValueError(
                f"stale operation baselines; review `just operation-baselines`: "
                f"changed or missing={changed}, unexpected={stale}"
            )
        return
    for name in changed:
        path = out / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(files[name])
    for name in stale:
        (out / name).unlink()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    files = snapshot(load_manifest(schema_binary()))
    sync(preserve_retired_groups(files, PINS), check=args.check)
    print(f"{len(files)} operation baseline files")


if __name__ == "__main__":
    main()
