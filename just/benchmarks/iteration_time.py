# /// script
# requires-python = ">=3.12"
# ///
"""Measure gate builds and tests on one fixed tree, one cold/warm pair per arm.

Run from a lane with --worktree pointing at an approved, dedicated checkout
with its own .venv; the script creates neither worktrees nor shared caches.
Pass the same scoped --package and --python selection to all arms.
Use --dry-run --tiny to inspect one single-crate Cargo baseline without work.
Logs, grants, per-file durations and Cargo HTML survive under target/iteration-*
there; only the scratch Cargo cache created for each completed arm is removed.
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import plistlib
import re
import shutil
import subprocess
import sys
import time
import tomllib
from contextlib import contextmanager
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from just.runtime import _slots_build, portable

GIB = 1024**3
DEFAULT_EDIT = "crates/bela-series/src/lib.rs"
TINY_EDIT = "crates/bela-polys-support/src/lib.rs"
NATIVE_EDIT = "crates/bela-native-polys/src/ops/native_common_factor.rs"
HUB_EDIT = "crates/bela-core/src/lib.rs"
WARM = ("cold", "mid-graph")


def profile(name, **settings):
    return {
        f"CARGO_PROFILE_{name.upper()}_{key.upper()}": str(value)
        for key, value in settings.items()
    }


def variants():
    return {
        "baseline": ("pydev", {}),
        "shared-test": ("test", {}),
        "pydev-opt1": ("pydev", profile("pydev", opt_level=1)),
        "pydev-opt2": ("pydev", profile("pydev", opt_level=2)),
        "pydev-hot": ("pydev", profile("pydev", opt_level=1)),
        "cgu32": ("pydev", profile("pydev", codegen_units=32)),
        "cgu64": ("pydev", profile("pydev", codegen_units=64)),
        "incremental0": ("pydev", {"CARGO_INCREMENTAL": "0"}),
        "incremental1": ("pydev", {"CARGO_INCREMENTAL": "1"}),
        "debug-none": (
            "pydev",
            dict(profile("test", debug=0), **profile("pydev", debug=0)),
        ),
        "debug-lines": (
            "pydev",
            dict(
                profile("test", debug="line-tables-only"),
                **profile("pydev", debug="line-tables-only"),
            ),
        ),
        "packed": (
            "pydev",
            dict(
                profile("test", split_debuginfo="packed"),
                **profile("pydev", split_debuginfo="packed"),
            ),
        ),
    }


def slots(jobs, *cmd, build=False):
    return [
        sys.executable,
        "just/slots.py",
        *(["--build"] if build else []),
        "-n",
        str(jobs),
        "--",
        *cmd,
    ]


def commands(a, phase):
    packages = [arg for name in a.package for arg in ("-p", name)]
    if a.tiny:
        return {
            "small-graph": slots(
                a.jobs, "cargo", "build", "--locked", "--timings", *packages, build=True
            )
        }
    ext = slots(
        a.jobs,
        "uv",
        "sync",
        "--locked",
        "--reinstall-package",
        "sympy_bela",
        "--verbose",
        "--config-setting=maturin.build-args=--profile pydev --timings",
        build=True,
    )
    if phase == "no-op-ext":
        # A no-op must exercise the real uv check, not a forced wheel rebuild.
        return {"ext": ["just", "build-ext"]}
    if phase in {"native-ext", "hub-ext"}:
        return {"ext": ext}
    stages = {
        "ext": ext,
        "rustbuild": slots(
            a.jobs,
            "cargo",
            "test",
            "--locked",
            "--no-run",
            "--timings",
            *packages,
            build=True,
        ),
        "rust": slots(
            a.jobs, "cargo", "test", "--locked", "--tests", "--no-fail-fast", *packages
        ),
    }
    stages["python"] = [
        "uv",
        "run",
        "--no-sync",
        "python",
        "just/testing/test_python.py",
        "-n",
        str(a.jobs),
        "--dist",
        "loadfile",
        # Match the gate's stored reference answers; the tests themselves
        # still run for every arm and phase.
        "--reference-mode=cached",
        *a.python,
    ]
    return stages


def git(root, *args):
    return subprocess.check_output(
        ["git", "-C", str(root), *args], text=True, timeout=30
    ).strip()


def pinned(root):
    if Path(git(root, "rev-parse", "--show-toplevel")).resolve() != root:
        raise ValueError(f"not a worktree root: {root}")
    head = git(root, "rev-parse", "HEAD")
    if git(root, "status", "--porcelain", "--untracked-files=all"):
        raise ValueError(f"measurement worktree is not clean: {root}")
    return head


@contextmanager
def configured(root, extension_profile, hot):
    """Change only temporary Cargo/Maturin configuration, not engine code."""
    updates = {}
    if extension_profile != "pydev":
        path = root / "pyproject.toml"
        original = path.read_bytes()
        changed, count = re.subn(
            rb'(?m)^profile = "pydev"$', b'profile = "test"', original
        )
        if (
            count != 1
            or tomllib.loads(changed.decode())["tool"]["maturin"]["profile"] != "test"
        ):
            raise ValueError(
                "expected one tool.maturin pydev profile in pyproject.toml"
            )
        updates[path] = (original, changed)
    if hot:
        # Cargo's profile package settings cannot be addressed by environment
        # variables. Merge the override into this arm's local workspace manifest.
        path = root / "Cargo.toml"
        original = path.read_bytes()
        changed = original.decode()
        profiles = tomllib.loads(changed)["profile"]["pydev"].get("package", {})
        for package in hot:
            if "opt-level" in profiles.get(package, {}):
                raise ValueError(f"{package} already has a pydev opt-level override")
            header = f"[profile.pydev.package.{package}]"
            if package in profiles:
                changed = changed.replace(header, header + "\nopt-level = 3", 1)
            else:
                changed += f"\n{header}\nopt-level = 3\n"
        updates[path] = (original, changed.encode())
    try:
        for path, (_, new) in updates.items():
            path.write_bytes(new)
        yield
    finally:
        for path, (old, _) in updates.items():
            path.write_bytes(old)


@contextmanager
def edit(root, relative):
    if relative is None:
        yield
        return
    path = root / relative
    old = path.stat()
    # Change one source, as Cargo fingerprints source mtimes. Do not perturb
    # contents, test selection, compiler flags, or the checkout's git tree.
    try:
        os.utime(path, None)
        yield
    finally:
        os.utime(path, ns=(old.st_atime_ns, old.st_mtime_ns))


def disk(path):
    """Retained bytes, not physical writes; count hardlinks only once."""
    totals = {
        "allocated": 0,
        "logical": 0,
        "loose_codegen_objects": 0,
        "incremental_allocated": 0,
    }
    seen = set()
    for directory, _, names in os.walk(path):
        incremental = "incremental" in Path(directory).relative_to(path).parts
        for name in names:
            stat = (Path(directory) / name).lstat()
            identity = stat.st_dev, stat.st_ino
            if stat.st_nlink > 1:
                if identity in seen:
                    continue
                seen.add(identity)
            allocated = (
                stat.st_blocks * 512 if hasattr(stat, "st_blocks") else stat.st_size
            )
            totals["allocated"] += allocated
            totals["logical"] += stat.st_size
            totals["loose_codegen_objects"] += name.endswith(".rcgu.o")
            if incremental:
                totals["incremental_allocated"] += allocated
    return totals


def device_writes():
    """Darwin block-device counters, not per-process or NAND writes."""
    if sys.platform != "darwin":
        return {}
    try:
        drivers = plistlib.loads(
            subprocess.check_output(
                [
                    "/usr/sbin/ioreg",
                    "-a",
                    "-r",
                    "-c",
                    "IOBlockStorageDriver",
                    "-d",
                    "1",
                ],
                timeout=10,
                stderr=subprocess.DEVNULL,
            )
        )
    except (OSError, subprocess.SubprocessError, plistlib.InvalidFileException):
        return {}
    counters = {}
    for driver in drivers:
        identifier = driver.get("IORegistryEntryID")
        value = driver.get("Statistics", {}).get("Bytes (Write)")
        if isinstance(identifier, int) and isinstance(value, int):
            counters[str(identifier)] = value
    return counters


def device_write_delta(before, after):
    # Do not report zero if a counter was missing, reset or a driver changed.
    if (
        not before
        or before.keys() != after.keys()
        or any(after[key] < before[key] for key in before)
    ):
        return None
    return {key: after[key] - before[key] for key in before}


def json_write(path, data):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    tmp.replace(path)


def timing_summary(path):
    """Read Cargo's measured units and the path into its last finishing unit."""
    text = path.read_text(encoding="utf-8")
    match = re.search(r"const UNIT_DATA = (\[.*?\n\]);", text, re.DOTALL)
    if not match or not (units := json.loads(match[1])):
        return {"unit_count": 0, "top_ten": [], "finish_chain": []}
    released = {}
    for unit in units:
        spans = dict(unit["sections"] or [])
        start = unit["start"]
        end = start + unit["duration"]
        # Cargo can unblock dependents before code generation completes.
        metadata = start + spans.get("frontend", {}).get("end", 0)
        for kind, at in (("unblocked_units", end), ("unblocked_rmeta_units", metadata)):
            for dependent in unit[kind]:
                if at >= released.get(dependent, (-1, None))[0]:
                    released[dependent] = (at, unit)
    chain = []
    tail = max(units, key=lambda unit: unit["start"] + unit["duration"])
    while tail and tail["i"] not in {unit["i"] for unit in chain}:
        chain.append(tail)
        tail = released.get(tail["i"], (None, None))[1]
    return {
        "unit_count": len(units),
        "top_ten": sorted(units, key=lambda unit: -unit["duration"])[:10],
        "finish_chain": chain[::-1],
    }


def timed(root, cmd, stage, out, env, timeout):
    out.mkdir(parents=True, exist_ok=True)
    grants = out / f"{stage}-grants.jsonl"
    target = Path(env["CARGO_TARGET_DIR"])
    env = dict(
        env,
        BELA_SLOTS_GRANT_FILE=str(grants),
        BELA_GATE_RUN_DIR=str(out),
    )
    if stage == "python":
        env.update(
            BELA_TEST_DURATIONS_JSON=str(out / "python-file-durations.json"),
            BELA_TEST_DURATIONS_DIR=str(out / "python-duration-reports"),
        )
    before = disk(target)
    timing_dir = target / "cargo-timings"
    existing_timings = set(timing_dir.glob("cargo-timing-*.html"))
    log = out / f"{stage}.log"
    print(f"{out.parent.name}/{out.name} {stage}: {log}", flush=True)
    writes_before = device_writes()
    start = time.monotonic()
    with (
        log.open("wb") as stream,
        subprocess.Popen(
            cmd,
            cwd=root,
            env=env,
            stdout=stream,
            stderr=subprocess.STDOUT,
            **portable.group_popen_kwargs(),
        ) as proc,
    ):
        try:
            code = proc.wait(timeout=timeout)
        except BaseException:
            portable.kill_tree(proc)
            raise
        wall = time.monotonic() - start
    writes = device_write_delta(writes_before, device_writes())
    for html in set(timing_dir.glob("cargo-timing-*.html")) - existing_timings:
        name = out / f"{stage}-{html.name}"
        shutil.copy2(html, name)
        json_write(name.with_suffix(".json"), timing_summary(name))
    held = (
        [json.loads(line) for line in grants.read_text().splitlines()]
        if grants.exists()
        else []
    )
    after = disk(target)
    data = {
        "command": cmd,
        "returncode": code,
        "wall_s": wall,
        "grants": held,
        "cpu_wait_s": sum(row["waited"] for row in held if "slots" in row),
        "build_wait_s": sum(row["waited"] for row in held if "slots" not in row),
        "disk": after,
        "disk_delta": {key: value - before[key] for key, value in after.items()},
        "machine_device_write_bytes": writes,
    }
    json_write(out / f"{stage}.json", data)
    if code:
        raise ValueError(f"{stage} exited {code}; see {log}")


def arm(a, root, results, variant, extension_profile, flags):
    out = results / variant
    out.mkdir()
    target = out / "cargo"
    env = {
        key: value
        for key, value in os.environ.items()
        if not key.startswith("CARGO_PROFILE_")
        and key
        not in {
            "CARGO_INCREMENTAL",
            "VIRTUAL_ENV",
            "UV_PROJECT_ENVIRONMENT",
            "PYO3_PYTHON",
        }
    }
    python = (
        root / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    )
    env.update(
        flags,
        CARGO_TARGET_DIR=str(target),
        UV_OFFLINE="1",
        CARGO_NET_OFFLINE="true",
        BELA_SLOTS_MAX_GRANT=str(a.jobs),
        PYO3_PYTHON=str(python),
    )
    json_write(
        out / "settings.json",
        {
            "maturin_profile": extension_profile,
            "overrides": flags,
            "hot": a.hot_crate if variant == "pydev-hot" else [],
            "jobs": a.jobs,
        },
    )
    phases = list(zip(WARM, (None, a.touch), strict=True))
    if variant == "baseline" and a.extra_edits:
        # Check the environment immediately after the cold build, while its
        # inputs (including source mtimes) still match the installed wheel.
        phases.insert(1, ("no-op-ext", None))
        phases.extend((("native-ext", NATIVE_EDIT), ("hub-ext", HUB_EDIT)))
    with configured(
        root, extension_profile, a.hot_crate if variant == "pydev-hot" else []
    ):
        for phase, relative in phases:
            writes_before = device_writes()
            with edit(root, relative):
                for stage, cmd in commands(a, phase).items():
                    if shutil.disk_usage(out).free < a.min_free_gib * GIB:
                        raise ValueError(
                            f"free space below {a.min_free_gib} GiB; stopped before {stage}"
                        )
                    timed(root, cmd, stage, out / phase, env, a.timeout)
                json_write(
                    out / phase / "device-writes.json",
                    device_write_delta(writes_before, device_writes()),
                )
        if a.backtrace and variant in {
            "baseline",
            "debug-none",
            "debug-lines",
            "packed",
        }:
            timed(
                root,
                slots(
                    a.jobs,
                    "cargo",
                    "test",
                    "--locked",
                    "-p",
                    "bela-par",
                    "--lib",
                    "lowest_index_panic_or_error_wins",
                    "--",
                    "--nocapture",
                    build=True,
                ),
                "rust-backtrace",
                out / "backtrace",
                dict(env, RUST_BACKTRACE="1"),
                a.timeout,
            )
    if not a.keep_artifacts:
        # Never delete the worktree's target/ nor a pre-existing cache.
        shutil.rmtree(target)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--worktree", type=Path, default=ROOT)
    ap.add_argument("--variant", action="append", choices=variants())
    ap.add_argument(
        "--package",
        action="append",
        default=[],
        help="scoped Rust package (repeatable)",
    )
    ap.add_argument(
        "--python",
        action="append",
        default=[],
        help="fixed pytest path/node id (repeatable)",
    )
    ap.add_argument(
        "--backtrace",
        action="store_true",
        help="capture an existing caught-panic test's frames for the debug profile arms",
    )
    ap.add_argument(
        "--tiny",
        action="store_true",
        help="select only a small Cargo graph; no Python",
    )
    ap.add_argument(
        "--touch",
        help=f"tracked Rust file for the warm mid-graph edit (default {DEFAULT_EDIT})",
    )
    ap.add_argument(
        "--extra-edits",
        action="store_true",
        help="baseline: additional no-op/native op/hub extension timings",
    )
    ap.add_argument(
        "--hot-crate",
        action="append",
        default=[],
        help="retain optimization level 3 for this crate in pydev-hot",
    )
    ap.add_argument("--jobs", type=int, default=1)
    ap.add_argument(
        "--timeout", type=float, default=2400, help="wall timeout per stage in seconds"
    )
    ap.add_argument("--min-free-gib", type=int, default=45)
    ap.add_argument("--keep-artifacts", action="store_true")
    ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()
    root = a.worktree.resolve()
    if a.jobs < 1 or a.timeout <= 0 or a.min_free_gib < 1:
        ap.error("jobs, timeout and disk reserve must be positive")
    if a.tiny:
        a.package = a.package or ["bela-polys-support"]
        if (
            a.variant not in (None, ["baseline"])
            or a.extra_edits
            or a.backtrace
            or a.python
        ):
            ap.error("--tiny runs only the baseline Cargo graph")
        a.variant = ["baseline"]
    elif not (a.package and a.python):
        ap.error("specify a fixed Rust and Python scope with --package and --python")
    a.touch = a.touch or (TINY_EDIT if a.tiny else DEFAULT_EDIT)
    matrix = variants()
    selected = a.variant or list(matrix)
    if len(set(selected)) != len(selected):
        ap.error("each variant may run only once per invocation")
    if "pydev-hot" in selected and not a.hot_crate:
        ap.error("specify the hot packages explicitly with --hot-crate")
    if a.dry_run:
        print(
            json.dumps(
                {
                    variant: {
                        "profile": matrix[variant][0],
                        "overrides": matrix[variant][1],
                        "cold_and_warm": commands(a, "cold"),
                        "warm_edit": a.touch,
                    }
                    for variant in selected
                },
                indent=2,
            )
        )
        return 0
    if (
        root == ROOT
        or os.environ.get("BELA_SLOTS")
        or os.environ.get(_slots_build.HELD)
    ):
        ap.error("use a dedicated --worktree, outside any inherited slot/build grant")
    try:
        head = pinned(root)
        for file in [a.touch, *([NATIVE_EDIT, HUB_EDIT] if a.extra_edits else [])]:
            if not (root / file).resolve().is_relative_to(root) or not git(
                root, "ls-files", "--", file
            ):
                raise ValueError(f"expected a tracked file for the warm edit: {file}")
        if (root / "target").resolve() != root / "target":
            raise ValueError("measurement worktree needs a local, non-symlink target/")
        if not a.tiny and (
            (root / ".venv").is_symlink()
            or not (
                root
                / ".venv"
                / ("Scripts/pytest.exe" if os.name == "nt" else "bin/pytest")
            ).is_file()
        ):
            raise ValueError(
                "provision the measurement worktree's own .venv with pytest first"
            )
        results = root / "target" / f"iteration-{time.time_ns()}"
        results.mkdir(parents=True)
        json_write(
            results / "run.json",
            {
                "head": head,
                "platform": platform.platform(),
                "arguments": vars(a) | {"worktree": str(root)},
                "rust": subprocess.check_output(
                    ["rustc", "--version"], text=True, timeout=30
                ).strip(),
            },
        )
        print(f"Measurements: {results}", flush=True)
        with _slots_build.gate_session():
            for variant in selected:
                arm(a, root, results, variant, *matrix[variant])
                if pinned(root) != head:
                    raise ValueError("measurement checkout changed between arms")
    except (ValueError, OSError, subprocess.SubprocessError) as exc:
        ap.exit(1, f"iteration-time: {exc}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
