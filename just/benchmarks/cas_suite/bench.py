"""Multi-system integration benchmark on Abbasi's suites; see
docs/notes/cas-integration-benchmark.md. Execute through just/benchmarks/cas_bench.py.

    run     integrate the selected problems with each system (batch processes)
    grade   verify every returned answer with the independent SymPy grader
    report  aggregate into summary.json and report.md
    all     run + grade + report
"""

import argparse
import fnmatch
import hashlib
import json
import os
import platform
import random
import shutil
import subprocess
import sys
from datetime import UTC, datetime
from pathlib import Path

from . import report
from .batches import run_batch
from .corpus import CACHE, EDITION, SHA256, URL, load

ROOT = Path(__file__).resolve().parents[3]
VENV_PYTHON = (
    ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
)
SYSTEMS = ("sympy", "sympy_bela", "fricas")


def system_specs(values):
    """NAME or NAME=PYTHON (point a bela system at another worktree's venv)."""
    specs = {}
    for value in values or SYSTEMS:
        name, _, python = value.partition("=")
        label, _, base = name.partition(":")  # e.g. rubi-2:bela-rubi=/path/python
        base = base or label
        if base not in SYSTEMS:
            raise SystemExit(f"unknown system {base!r}; choose from {SYSTEMS}")
        if base == "fricas" and not (
            os.environ.get("BELA_FRICAS") or shutil.which("fricas")
        ):
            print("fricas not found; skipping", file=sys.stderr)
            continue
        specs[label] = {"system": base, "python": python or str(VENV_PYTHON)}
    return specs


def select(args):
    suites = load(args.cache)
    chosen = []
    for name, rows in suites.items():
        if args.suite and not any(fnmatch.fnmatchcase(name, p) for p in args.suite):
            continue
        rng = random.Random(f"{args.seed}:{name}")  # stable per suite
        k = max(args.min_per_suite, round(len(rows) * args.fraction))
        if args.max_per_suite:
            k = min(k, args.max_per_suite)
        picked = rng.sample(rows, min(k, len(rows)))
        chosen.extend(sorted(picked, key=lambda p: p.number))
    return [
        {
            **p.record(),
            "id": f"{p.suite}#{p.number}",
            "seed": f"{args.seed}:{p.suite}:{p.number}",
        }
        for p in chosen
    ]


def done_ids(path):
    if not path.exists():
        return set()
    return {
        json.loads(line)["id"] for line in path.read_text(encoding="utf-8").splitlines() if line.strip()
    }


def parallel_batches(batches, jobs, work):
    from concurrent.futures import ThreadPoolExecutor

    import slots

    def guarded(batch):
        with slots.unit():
            return work(batch)

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for future in [pool.submit(guarded, b) for b in batches]:
            future.result()


def run_systems(args, out, problems):
    import threading

    lock = threading.Lock()
    for label, spec in system_specs(args.system).items():
        path = out / f"raw-{label}.jsonl"
        todo = [p for p in problems if p["id"] not in done_ids(path)]
        print(f"{label}: {len(todo)} problems to integrate", flush=True)
        command = [spec["python"], "-u", "-m", "just.benchmarks.cas_suite.batch_worker"]
        if args.background and sys.platform == "darwin":
            command = ["/usr/sbin/taskpolicy", "-b", *command]
        batches = [todo[i : i + args.batch] for i in range(0, len(todo), args.batch)]
        count, total = [0], len(todo)

        def work(
            batch,
            label=label,
            spec=spec,
            path=path,
            command=command,
            count=count,
            total=total,
        ):
            requests = [
                {k: p[k] for k in ("id", "integrand", "variable")} for p in batch
            ]
            for request, record, info in run_batch(
                command,
                {"system": spec["system"]},
                requests,
                cwd=ROOT,
                timeout=args.timeout,
            ):
                row = {"id": request["id"], "system": label, **record, "worker": info}
                with lock, path.open("a") as fh:
                    fh.write(json.dumps(row) + "\n")
                    count[0] += 1
                    if count[0] % 25 == 0:
                        print(f"  {label}: {count[0]}/{total}", flush=True)

        parallel_batches(batches, args.jobs, work)


def grade_systems(args, out, problems):
    import threading

    lock = threading.Lock()
    by_id = {p["id"]: p for p in problems}
    for raw in sorted(out.glob("raw-*.jsonl")):
        label = raw.stem.removeprefix("raw-")
        wanted = {v.partition("=")[0].partition(":")[0] for v in args.system or ()}
        if wanted and label not in wanted:
            continue
        path = out / f"graded-{label}.jsonl"
        done = done_ids(path)
        rows = [json.loads(l) for l in raw.read_text(encoding="utf-8").splitlines() if l.strip()]
        todo = [r for r in rows if r["status"] == "returned" and r["id"] not in done]
        print(f"grading {label}: {len(todo)} answers", flush=True)
        command = [args.grader_python, "-u", "-m", "just.benchmarks.cas_suite.grade_worker"]
        if args.background and sys.platform == "darwin":
            command = ["/usr/sbin/taskpolicy", "-b", *command]
        batches = [todo[i : i + args.batch] for i in range(0, len(todo), args.batch)]

        def work(batch, path=path, command=command):
            requests = [
                {
                    "id": r["id"],
                    "integrand": by_id[r["id"]]["integrand"],
                    "variable": by_id[r["id"]]["variable"],
                    "optimal": by_id[r["id"]].get("optimal"),
                    "seed": by_id[r["id"]]["seed"],
                    "result": r["result"],
                }
                for r in batch
            ]
            for request, record, info in run_batch(
                command, {}, requests, cwd=ROOT, timeout=args.grade_timeout
            ):
                if record["status"] == "timeout":
                    # Keep the numerical verdict if it arrived before the cap.
                    record["verdict"] = record.get("numeric_verdict", "unverifiable")
                    record["symbolic_zero"] = "timeout"
                if "verdict" not in record:
                    record["verdict"] = "unverifiable"
                with lock, path.open("a") as fh:
                    fh.write(
                        json.dumps({"id": request["id"], **record, "grader": info})
                        + "\n"
                    )

        parallel_batches(batches, args.jobs, work)


def harness_hashes():
    files = sorted(
        [*Path(__file__).parent.glob("*.py"), ROOT / "just" / "benchmarks" / "cas_bench.py"]
    )
    return {
        str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
        for p in files
        if p.exists()
    }


def main(argv=None):
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("command", choices=["run", "grade", "report", "all", "list"])
    ap.add_argument(
        "--out", type=Path, help="run directory (default target/cas-bench/<UTC>)"
    )
    ap.add_argument(
        "--system",
        action="append",
        help=f"NAME[=PYTHON] or LABEL:NAME=PYTHON; default {SYSTEMS}",
    )
    ap.add_argument("--suite", action="append", default=[], help="suite-name glob")
    ap.add_argument(
        "--fraction", type=float, default=0.2, help="seeded fraction per suite"
    )
    ap.add_argument("--min-per-suite", type=int, default=1)
    ap.add_argument("--max-per-suite", type=int)
    ap.add_argument("--seed", type=int, default=1729)
    ap.add_argument(
        "--timeout", type=float, default=60, help="per-problem integration cap (s)"
    )
    ap.add_argument(
        "--grade-timeout",
        type=float,
        default=60,
        help="per-answer verification cap (s)",
    )
    ap.add_argument("--batch", type=int, default=20, help="problems per process")
    ap.add_argument("--jobs", type=int, default=1)
    ap.add_argument("--cache", type=Path, default=CACHE)
    ap.add_argument("--grader-python", default=str(VENV_PYTHON))
    ap.add_argument("--background", action="store_true", help="macOS taskpolicy -b")
    args = ap.parse_args(argv)
    import slots

    out = args.out or ROOT / "target" / "cas-bench" / datetime.now(UTC).strftime(
        "%Y%m%dT%H%M%SZ"
    )
    out.mkdir(parents=True, exist_ok=True)
    problems_path = out / "problems.jsonl"
    if problems_path.exists():
        problems = [json.loads(l) for l in problems_path.read_text(encoding="utf-8").splitlines()]
    else:
        problems = select(args)
        problems_path.write_text("".join(json.dumps(p) + "\n" for p in problems), encoding="utf-8", newline="\n")
    if args.command == "list":
        print(f"{len(problems)} problems in {out}")
        return
    meta_path = out / "run.json"
    meta = json.loads(meta_path.read_text(encoding="utf-8")) if meta_path.exists() else {}
    meta.setdefault("invocations", []).append(
        {
            "argv": sys.argv[1:] if argv is None else argv,
            "utc": datetime.now(UTC).isoformat(),
            "git_revision": subprocess.run(
                ["git", "rev-parse", "HEAD"],
                cwd=ROOT,
                capture_output=True,
                text=True,
                check=False,
                encoding="utf-8",
            ).stdout.strip(),
            "harness_sha256": harness_hashes(),
        }
    )
    meta.update(
        corpus={"edition": EDITION, "url": URL, "sha256": SHA256},
        selection={
            "seed": args.seed,
            "fraction": args.fraction,
            "min_per_suite": args.min_per_suite,
            "max_per_suite": args.max_per_suite,
            "suites": args.suite,
            "problems": len(problems),
        },
        machine={
            "platform": platform.platform(),
            "machine": platform.machine(),
            "cpus": os.cpu_count(),
        },
    )
    if args.command in {"run", "all"}:
        integration = meta.setdefault("integration", {"systems": {}})
        integration.update(timeout_seconds=args.timeout, batch=args.batch)
        for label, spec in system_specs(args.system).items():
            integration["systems"][label] = {
                **spec,
                "timeout_seconds": args.timeout,
                "jobs": args.jobs,
                "background": args.background,
            }
    if args.command in {"grade", "all"}:
        meta["grading"] = {
            "timeout_seconds": args.grade_timeout,
            "python": args.grader_python,
        }
    meta_path.write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8", newline="\n")
    if args.command != "report":  # reporting is light; it needs no CPU slot
        with slots.allot(args.jobs, label="CAS bench") as granted:
            args.jobs = min(args.jobs, granted)
            if args.command in {"run", "all"}:
                run_systems(args, out, problems)
            if args.command in {"grade", "all"}:
                grade_systems(args, out, problems)
    report.write(out, problems, meta)
    print(f"report: {out / 'report.md'}")
