# /// script
# requires-python = ">=3.12"
# ///
"""Incremental re-gate. A retry is NOT a replacement for the final full gate.

just test-retry [--failed-only] [--dry-run]
The default journal is worktree-local target/test-gate.json, never a shared
CARGO_TARGET_DIR. --record permits synthetic journals and automation.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os
import subprocess
import uuid

from just.checks import gate_record
from just.testing import test_quick

ROOT = Path(__file__).resolve().parents[2]
UV = ["uv", "run", "--no-sync"]
NOTICE = "A final full gate is still needed before landing unless your policy says otherwise."


def rust_packages(root, files, metadata):
    """Changed workspace crates plus their transitive workspace dependents."""
    members = set(metadata["workspace_members"])
    packages = {p["id"]: p for p in metadata["packages"] if p["id"] in members}
    changed = set()
    if {"Cargo.toml", "Cargo.lock", ".cargo/config.toml"} & set(files):
        changed.update(members)
    for identity, package in packages.items():
        directory = Path(package["manifest_path"]).resolve().parent
        for name in files:
            if (root / name).resolve().is_relative_to(directory):
                changed.add(identity)
    if not metadata.get("resolve"):
        raise ValueError("Cargo metadata has no resolved dependency graph")
    reverse = {}
    for node in metadata["resolve"]["nodes"]:
        for dependency in node["dependencies"]:
            reverse.setdefault(dependency, set()).add(node["id"])
    pending = list(changed)
    while pending:
        for identity in reverse.get(pending.pop(), ()):
            if identity not in changed:
                changed.add(identity)
                pending.append(identity)
    return sorted(packages[p]["name"] for p in changed & members)


def task(stage, args, settings=None, **details):
    return {"stage": stage, "args": args, "settings": settings or {}, **details}


def python_batches(nodeids, limit=8000):
    """Bound argv size on Windows too; do not use shell quoting/response syntax."""
    batch, size = [], 0
    for nodeid in nodeids:
        if batch and size + len(nodeid) > limit:
            yield batch
            batch, size = [], 0
        batch.append(nodeid)
        size += len(nodeid) + 3
    if batch:
        yield batch


def plan(root, record, files, metadata=None, failed_only=False):
    tasks = []
    for batch in python_batches(record["failed_python"]):
        tasks.append(task("python", ["--slow", *batch], selected=batch))
    rust = list(record["failed_rust"])
    if not failed_only:
        if files:
            targets = test_quick.infer_targets(set(files))
            args, settings = test_quick.selection(targets, root, files=files)
            if targets is None or (
                not targets and args[0].startswith("--prestart-guards=")
            ):
                raise ValueError(
                    "Quick selection would run everything, not a scoped retry; "
                    "run the full gate with just test instead"
                )
            tasks.append(task("python", args, settings, quick=True))
        if metadata is not None:
            rust += [
                {"cargo_args": ["-p", name, "--tests"], "tests": []}
                for name in rust_packages(root, files, metadata)
            ]
    seen = set()
    for target in rust:
        key = tuple(target["cargo_args"])
        if key not in seen:
            seen.add(key)
            tasks.append(task("rust", list(key), target=target))
    other = set(record["other_failed_stages"])
    if "interrupted-full-gate" in other:
        other.remove("interrupted-full-gate")
        other.update(("python", "rust", "report"))
    known = {"build-ext", "rust-build", "python", "rust", "report"}
    if unknown := other - known:
        raise ValueError(f"Unknown failed stages: {sorted(unknown)}; run the full gate")
    for stage in sorted(other - {"build-ext"}):
        args = ["--slow", "--prestart-guards", "tests/py"] if stage == "python" else []
        tasks.append(task(stage, args, whole=True))
    return tasks


def command(item):
    stage, args = item["stage"], item["args"]
    if stage == "python":
        args = [
            "-q",
            "-n",
            os.environ.get("BELA_TEST_JOBS", "4"),
            "--dist",
            "loadfile",
            *args,
        ]
    elif stage == "rust":
        args = ["--", *args] if args else ["--skip-doctests", "--include-ignored"]
    elif stage == "rust-build":
        stage, args = "rust", ["--skip-doctests", "--build-only"]
    return [*UV, f"just/testing/test_{stage}.py", *args]


def execute(root, record, tasks, path, run=None):
    """Journal each finished step; interruption never discards pending failures."""
    run = run or subprocess.run
    failed_rust = {tuple(t["cargo_args"]): t for t in record["failed_rust"]}
    other = set(record["other_failed_stages"]) - {"interrupted-full-gate"}
    other.update(item["stage"] for item in tasks if item.get("whole"))
    identity = gate_record.snapshot(root)
    record["full_gate_required"] = True
    record["retry_complete"] = False
    gate_record.atomic_json(path, record)
    env = dict(os.environ)
    # build-ext delegates rebuilds to slots.py --build, exactly like the full gate.
    code = run(["just", "build-ext"], cwd=root, env=env, check=False).returncode
    if code:
        other.add("build-ext")
        record["other_failed_stages"] = sorted(other)
        gate_record.atomic_json(path, record)
        return code
    other.discard("build-ext")
    result = 0
    for item in tasks:
        directory = root / "target" / "gate-runs" / uuid.uuid4().hex
        directory.mkdir(parents=True, exist_ok=True)
        settings = dict(env)
        # Do not accidentally inherit a previous scoped guard for failed tests.
        settings.pop("SYMPY_SUITE_ONLY", None)
        settings.update(item["settings"])
        settings[gate_record.ENV] = str(directory)
        stage = item["stage"]
        print(
            f"test-retry: {stage}: {' '.join(item['args']) or '(whole stage)'}",
            flush=True,
        )
        status = run(command(item), cwd=root, env=settings, check=False).returncode
        result = result or status
        if stage in ("python", "rust"):
            failures, unknown = gate_record.read_stage(directory, stage, status)
            if stage == "python":
                remaining = set(record["failed_python"])
                if not unknown:
                    if item.get("whole"):
                        remaining.clear()
                    else:
                        remaining -= set(item.get("selected", []))
                record["failed_python"] = sorted(remaining | set(failures))
            elif stage == "rust":
                if unknown and item["args"]:
                    # A scoped compile/harness crash still has a known target.
                    failures = [item["target"]]
                    unknown = False
                if not unknown:
                    if item.get("whole"):
                        failed_rust.clear()
                    else:
                        failed_rust.pop(tuple(item["args"]), None)
                for target in failures:
                    failed_rust[tuple(target["cargo_args"])] = target
                record["failed_rust"] = list(failed_rust.values())
            if unknown:
                other.add(stage)
            elif item.get("whole"):
                other.discard(stage)
        elif status:
            other.add(stage)
        else:
            other.discard(stage)
        record["other_failed_stages"] = sorted(other)
        gate_record.atomic_json(path, record)
    # Keep the full-gate origin, but advance the retry baseline after every
    # planned step was attempted. Dirty paths are always conservatively rechecked.
    record.setdefault("full_gate_head", record["head"])
    for key in ("head", "tree_hash", "worktree_hash", "dirty_files"):
        record[key] = identity[key]
    record["retry_complete"] = True
    record["other_failed_stages"] = sorted(other)
    record["returncode"] = result
    gate_record.atomic_json(path, record)
    return result


def validate(record, root):
    if record["schema"] != gate_record.SCHEMA:
        raise ValueError("Unsupported gate journal schema")
    if record["worktree"] != str(root.resolve()):
        raise ValueError("Gate journal belongs to another worktree")
    for key in ("head", "tree_hash", "worktree_hash"):
        if not isinstance(record[key], str):
            raise TypeError(f"Invalid journal field: {key}")
    for key in ("dirty_files", "failed_python", "other_failed_stages"):
        if not isinstance(record[key], list) or not all(
            isinstance(v, str) for v in record[key]
        ):
            raise ValueError(f"Invalid journal field: {key}")
    if not isinstance(record["failed_rust"], list):
        raise TypeError("Invalid journal field: failed_rust")
    for target in record["failed_rust"]:
        if not isinstance(target, dict) or not isinstance(
            target.get("cargo_args"), list
        ):
            raise TypeError("Invalid Rust retry target")
        if not all(isinstance(arg, str) for arg in target["cargo_args"]):
            raise ValueError("Invalid Rust retry arguments")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--failed-only", action="store_true")
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="print selection without building/running",
    )
    parser.add_argument("--record", type=Path)
    args = parser.parse_args(argv)
    path = args.record or gate_record.result_path(ROOT)
    try:
        record = json.loads(path.read_text(encoding="utf-8"))
        validate(record, ROOT)
        files = (
            []
            if args.failed_only
            else sorted(
                set(gate_record.changed_files(ROOT, record["head"]))
                | set(record["dirty_files"])
            )
        )
        metadata = None
        if not args.failed_only and any(
            name.startswith(("crates/", ".cargo/"))
            or name in ("Cargo.toml", "Cargo.lock")
            for name in files
        ):
            metadata = json.loads(
                subprocess.check_output(
                    ["cargo", "metadata", "--format-version", "1"],
                    cwd=ROOT,
                )
            )
            # Metadata may refresh Cargo.lock after a manifest edit. Include
            # that change too rather than silently narrowing the quick scope.
            files = sorted(
                set(files) | set(gate_record.changed_files(ROOT, record["head"]))
            )
        tasks = plan(ROOT, record, files, metadata, args.failed_only)
    except (
        OSError,
        ValueError,
        KeyError,
        TypeError,
        subprocess.CalledProcessError,
    ) as error:
        print(
            f"test-retry: {error}. Run just test to create a valid journal.",
            file=sys.stderr,
        )
        return 2
    print(
        f"test-retry: {len(files)} changed paths; {len(tasks)} selections; record {path}"
    )
    print("Extension: just build-ext (slot/build-lock guarded); selection:")
    for item in tasks:
        print(f"  {' '.join(command(item))}")
        if item["settings"]:
            print(f"    environment: {item['settings']}")
    print(NOTICE, flush=True)
    if args.dry_run:
        return 0
    if not tasks and not record["other_failed_stages"]:
        print("No failures or changed-file scopes to rerun.")
        return 0
    try:
        code = execute(ROOT, record, tasks, path)
    except (OSError, ValueError) as error:
        print(
            f"test-retry interrupted: {error}; journal retains pending failures",
            file=sys.stderr,
        )
        return 2
    print(
        f"Retry exit={code}; remaining Python={len(record['failed_python'])}, "
        f"Rust targets={len(record['failed_rust'])}, "
        f"other={record['other_failed_stages']}"
    )
    print(NOTICE)
    return code


if __name__ == "__main__":
    raise SystemExit(main())
