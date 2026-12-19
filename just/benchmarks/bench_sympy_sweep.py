# /// script
# requires-python = ">=3.12"
# ///
"""Sweep the installed SymPy pytest corpus using matched cold/warm medians.

    just bench-sympy-sweep --out target/sympy-perf
    just bench-sympy-sweep --out target/sympy-perf --report
    just bench-sympy-sweep --out target/sympy-perf --profile

By default every installed test_*.py is attempted (fixtures, classes and
individual parametrizations included). Positional paths select file prefixes.
Raw records are checkpointed by file, engine and repetition. The report only
compares items that passed all invocations on both engines. The separate
profiling pass profiles both engines without mixing instrumented timings into
those medians. The slowdown allowlist annotates rows; it never hides them.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import importlib.machinery
import importlib.metadata
import importlib.util
import json
import os
import platform
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

import slots

from just.benchmarks._sympy_sweep_report import profile_plan, report
from just.benchmarks.sympy_ground import (
    GROUND_TYPES,
    timing_engines,
    timing_env,
    timing_module,
)
from just.runtime.portable import group_popen_kwargs, kill_tree

WORKER = HERE / "_sympy_sweep_worker.py"
ENGINES = ("sympy", "sympy_bela")


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    pending = path.with_suffix(".tmp")
    pending.write_text(json.dumps(value, sort_keys=True) + "\n", encoding="utf-8")
    pending.replace(path)


def inventory(prefixes):
    base = Path(importlib.util.find_spec("sympy").origin).resolve().parent
    files = sorted(p.relative_to(base).as_posix() for p in base.rglob("test_*.py"))
    for prefix in prefixes:
        if not any(rel.startswith(prefix) for rel in files):
            raise ValueError(f"no installed test files for prefix {prefix!r}")
    return base, [
        rel for rel in files if not prefixes or rel.startswith(tuple(prefixes))
    ]


def target_selection(path, files, include_noise=False):
    """Group a target TSV by test file, deduplicating cold/warm rows."""
    selected = {}
    with path.open(newline="", encoding="utf-8") as stream:
        reader = csv.DictReader(stream, delimiter="\t")
        if not {"node", "likely_noise"} <= set(reader.fieldnames or ()):
            raise ValueError("expected TSV columns node and likely_noise")
        allowed = set(files)
        for row in reader:
            if row["likely_noise"] not in {"0", "1"}:
                raise ValueError(f"invalid likely_noise flag on line {reader.line_num}")
            if row["likely_noise"] == "1" and not include_noise:
                continue
            node = row["node"]
            rel, sep, key = node.partition("::")
            if not rel or not sep or not key:
                raise ValueError(
                    f"invalid pytest ID on line {reader.line_num}: {node!r}"
                )
            if rel in allowed:
                selected.setdefault(rel, {})[node] = None
    if not selected:
        raise ValueError("no TSV items in the selected installed test files")
    return selected


def cpu_settings(cpu):
    directory = Path(f"/sys/devices/system/cpu/cpu{cpu}/cpufreq")
    return {
        p.name: p.read_text(encoding="utf-8").strip()
        for p in directory.glob("scaling_*")
        if p.name in {"scaling_governor", "scaling_min_freq", "scaling_max_freq"}
    }


def extension_path(expected=None):
    package = importlib.util.find_spec("sympy_bela")
    extension = (
        importlib.machinery.PathFinder.find_spec(
            "sympy_bela._sympy_bela", package.submodule_search_locations
        )
        if package and package.submodule_search_locations
        else None
    )
    if not extension or not extension.origin:
        raise ValueError(f"no bela extension found by {sys.executable}")
    actual = Path(extension.origin).resolve()
    if expected is not None and actual != expected.resolve():
        raise ValueError(
            f"{sys.executable} found {actual}; expected {expected.resolve()}"
        )
    return actual


def manifest(args, base, files):
    extension = extension_path(args.expect_extension)
    return {
        "files": {rel: digest(base / rel) for rel in files},
        "tools": {
            p.relative_to(ROOT).as_posix(): digest(p)
            for p in (
                Path(__file__),
                WORKER,
                HERE / "_sympy_sweep_report.py",
                ROOT / "bench/_sympy_redirect.py",
                ROOT / "bench/sympy_suite.py",
            )
        },
        "commit": subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
        ).strip(),
        "extension_path": str(extension),
        "extension_sha256": digest(extension),
        "python_executable": sys.executable,
        "python": platform.python_version(),
        "platform": platform.platform(),
        "dependencies": {
            pkg: importlib.metadata.version(pkg)
            for pkg in ("sympy", "python-flint", "pytest", "hypothesis")
        },
        "samples": args.samples,
        "warm": args.warm,
        "seed": args.seed,
        "timeout": args.timeout,
        "file_timeout": args.file_timeout,
        "ground_types": args.ground_types,
        "engines": list(timing_engines(ENGINES, args.ground_types)),
        "jobs": args.jobs,
        "cpus": {str(cpu): cpu_settings(cpu) for cpu in args.cpus},
    }


def launch(args, rel, engine, events, cpu, picked=None, direct=False):
    events.unlink(missing_ok=True)
    cmd = [
        sys.executable,
        str(WORKER),
        timing_module(engine),
        rel,
        str(events),
        "--config",
        str(args.out / "pytest.ini"),
        "--warm",
        str(args.warm),
        "--timeout",
        str(args.timeout),
        "--seed",
        str(args.seed),
    ]
    if picked:
        cmd += ["--select", json.dumps(picked)]
    if direct:
        cmd.append("--direct")
    if cpu is not None:
        cmd += ["--cpu", str(cpu)]
    env = slots.limit_threads(
        dict(
            os.environ,
            PYTEST_DISABLE_PLUGIN_AUTOLOAD="1",
            PYTEST_ADDOPTS="",
            PYTHONHASHSEED="0",
            SYMPY_GROUND_TYPES="python",  # bela uses SymPy's test framework, not its timing backend.
        )
    )
    with (
        events.with_suffix(".log").open("wb") as log,
        subprocess.Popen(
            cmd,
            cwd=ROOT,
            env=timing_env(engine, env),
            stdout=log,
            stderr=subprocess.STDOUT,
            **group_popen_kwargs(),
        ) as proc,
    ):
        try:
            status = proc.wait(
                timeout=args.timeout + 15 if direct else args.file_timeout
            )
        except subprocess.TimeoutExpired:
            kill_tree(proc)
            status = "timeout"
        except BaseException:
            kill_tree(proc)
            raise
    records = []
    if events.exists():
        for line in events.read_text(encoding="utf-8").splitlines():
            try:
                records.append(json.loads(line))
            except json.JSONDecodeError:
                # A killed child can leave a partially written final record.
                records.append({"kind": "collection", "status": "truncated record"})
    return status, records


def collect(args, rel, engine, path, cpu, picked):
    events = path.with_suffix(".jsonl")
    path.parent.mkdir(parents=True, exist_ok=True)
    status, records = launch(args, rel, engine, events, cpu, picked)
    ids = next((r["ids"] for r in records if r["kind"] == "inventory"), [])
    trials = {r["id"]: r for r in records if r["kind"] == "trial"}
    backend = "fork"
    if any(r["kind"] == "spawn" for r in records):
        backend = "spawn"
        for i, key in enumerate(ids):
            selection = {key: picked[key] if picked else None}
            code, result = launch(
                args,
                rel,
                engine,
                events.with_suffix(f".{i}.jsonl"),
                cpu,
                selection,
                direct=True,
            )
            trials[key] = next(
                (r for r in result if r["kind"] == "trial"),
                {
                    "id": key,
                    "cold": {"status": f"spawn worker exit: {code}"},
                    "warm": [],
                },
            )
    write_json(
        path,
        {
            "exit": status,
            "backend": backend,
            "items": ids,
            "cpu": cpu,
            "collection": [r for r in records if r["kind"] == "collection"],
            "trials": trials,
        },
    )


def run_shard(args, files, shard, selected):
    cpu = args.cpus[shard] if args.cpus else None
    mode = "profiles" if args.profile else "samples"
    for file_index, rel in files:
        with slots.unit():
            for i in range(1 if args.profile else args.samples):
                order = timing_engines(ENGINES, args.ground_types)[
                    :: (-1 if (file_index + i) % 2 else 1)
                ]
                for engine in order:
                    path = (
                        args.out
                        / mode
                        / str(i)
                        / engine
                        / Path(rel).with_suffix(".json")
                    )
                    if not path.exists():
                        collect(
                            args,
                            rel,
                            engine,
                            path,
                            cpu,
                            selected.get(rel),
                        )
        print(f"{mode}: {rel}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prefixes", nargs="*")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument(
        "--targets", type=Path, help="TSV with node and likely_noise columns"
    )
    parser.add_argument(
        "--include-noise",
        action="store_true",
        help="keep likely_noise rows in --targets",
    )
    parser.add_argument(
        "--report", action="store_true", help="render existing artifacts without timing"
    )
    parser.add_argument(
        "--profile",
        action="store_true",
        help="profile cases over 1.10x (both engines)",
    )
    parser.add_argument(
        "--expect-extension", type=Path, help="require this exact bela extension path"
    )
    parser.add_argument("--samples", type=int, default=3)
    parser.add_argument(
        "--warm",
        type=int,
        default=2,
        help="cache-retaining repetitions after each cold call",
    )
    parser.add_argument("--seed", type=int, default=0)
    parser.add_argument(
        "--timeout",
        type=float,
        default=8,
        help="per item, including cold and warm calls",
    )
    parser.add_argument("--file-timeout", type=float, default=480)
    parser.add_argument(
        "--ground-types", choices=(*GROUND_TYPES, "both"), default="both"
    )
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument(
        "--cpus",
        type=lambda s: [int(c) for c in s.split(",")],
        default=[],
        help="Linux affinity: one distinct CPU per worker, e.g. 2,4",
    )
    args = parser.parse_args()
    args.out = args.out.resolve()
    if args.report:
        report(args.out)
        return
    if (
        min(args.jobs, args.samples, args.warm) < 1
        or not 0 < args.timeout < args.file_timeout
    ):
        parser.error(
            "jobs, samples and warm must be positive; require 0 < timeout < file-timeout"
        )
    if args.cpus and (
        len(set(args.cpus)) != args.jobs
        or len(args.cpus) != args.jobs
        or not hasattr(os, "sched_getaffinity")
        or not set(args.cpus) <= os.sched_getaffinity(0)
    ):
        parser.error("supply exactly one distinct, permitted Linux CPU for each job")
    try:
        base, files = inventory(args.prefixes)
        selected = (
            target_selection(args.targets, files, args.include_noise)
            if args.targets
            else {}
        )
        if selected:
            files = [rel for rel in files if rel in selected]
        config = manifest(args, base, files)
    except ValueError as e:
        parser.error(str(e))
    if args.targets:
        config["targets"] = {rel: sorted(picked) for rel, picked in selected.items()}
    record = args.out / "manifest.json"
    if record.exists():
        if json.loads(record.read_text(encoding="utf-8")) != config:
            parser.error(
                "existing manifest differs; use the original settings/artifacts or a new output directory"
            )
    elif args.profile:
        parser.error("run a timing sweep before profiling")
    else:
        write_json(record, config)
    (args.out / "pytest.ini").write_text("[pytest]\n", encoding="utf-8")
    if args.profile:
        selected = profile_plan(args.out, config)
        files = [rel for rel in files if rel in selected]
    with (
        slots.allot(args.jobs, "matched upstream benchmark") as jobs,
        ThreadPoolExecutor(max_workers=jobs) as pool,
    ):
        numbered = list(enumerate(files))
        futures = [
            pool.submit(run_shard, args, numbered[i::jobs], i, selected)
            for i in range(jobs)
        ]
        for future in futures:
            future.result()
    report(args.out)


if __name__ == "__main__":
    main()
