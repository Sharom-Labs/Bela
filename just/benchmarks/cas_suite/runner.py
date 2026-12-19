"""Bounded subprocess orchestration; execute through just/benchmarks/cas_suite_run.py."""

import argparse
import fnmatch
import hashlib
import json
import math
import os
import platform
import queue
import random
import subprocess
import sys
import threading
import time
from collections import Counter, defaultdict, deque
from concurrent.futures import ThreadPoolExecutor, as_completed
from datetime import UTC, datetime
from pathlib import Path

import psutil

from .corpus import CACHE, EDITION, REPORT, SHA256, URL, load
from .worker import PREFIX

ROOT = Path(__file__).resolve().parents[3]
WORKER = Path(__file__).with_name("worker.py")
PYTHON = ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
STATUSES = (
    "solved",
    "numerically_consistent",
    "numerically_inconsistent",
    "unevaluated",
    "timeout",
    "error",
    "unverifiable",
)


def supervise(
    command,
    problem,
    *,
    timeout=180.0,
    verify_timeout=30.0,
    setup_timeout=60.0,
    abort=None,
):
    """Hard elapsed phase caps, also sampling CPU for killed/crashed workers.

    One subprocess, no reusable interpreter pool. Slots are held by the caller.
    Threads here only drain output; no unaccounted computational process pools.
    """
    start = time.perf_counter()
    env = dict(
        os.environ,
        PYTHONHASHSEED="0",
        OMP_NUM_THREADS="1",
        OPENBLAS_NUM_THREADS="1",
        MKL_NUM_THREADS="1",
        RAYON_NUM_THREADS="1",
    )
    # Do not accidentally benchmark another worktree through inherited import paths.
    env.pop("PYTHONPATH", None)
    env.pop("PYTHONHOME", None)
    env["PYTHONNOUSERSITE"] = "1"
    proc = subprocess.Popen(
        command,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
        env=env,
        cwd=ROOT,
    )
    events = queue.Queue()
    tail = deque(maxlen=8)

    def read():
        try:
            for line in proc.stdout:
                if line.startswith(PREFIX):
                    try:
                        events.put(json.loads(line[len(PREFIX) :]))
                    except ValueError:
                        tail.append(line[-500:])
                else:
                    tail.append(line[-500:])
        finally:
            events.put(None)

    reader = threading.Thread(target=read, daemon=True)
    reader.start()
    stage, phase_cpu, sampled_cpu = "startup", 0.0, None
    deadline = start + setup_timeout
    result = {"leaf_size": None, "integration_cpu_seconds": None}
    try:
        monitor = psutil.Process(proc.pid)
    except psutil.NoSuchProcess:
        monitor = None
    try:
        proc.stdin.write(json.dumps(problem) + "\n")
        proc.stdin.close()
        while True:
            try:
                if monitor is None:
                    raise psutil.NoSuchProcess(proc.pid)
                cpu = monitor.cpu_times()
                sampled_cpu = cpu.user + cpu.system
            except (psutil.NoSuchProcess, psutil.AccessDenied):
                pass
            if abort is not None and abort.is_set():
                result.update(status="error", error="interrupted", error_phase=stage)
                break
            if time.perf_counter() >= deadline:
                result.update(
                    status=(
                        "unverifiable"
                        if stage in {"verify", "analyze"}
                        else "timeout"
                        if stage == "integrate"
                        else "error"
                    ),
                    error=f"{stage} elapsed timeout",
                    error_phase=stage,
                )
                if stage == "verify":
                    result["verification"] = "timeout"
                if stage == "integrate":
                    result["integration_cpu_seconds"] = (
                        max(0, sampled_cpu - phase_cpu)
                        if sampled_cpu is not None
                        else None
                    )
                break
            try:
                event = events.get(
                    timeout=min(0.05, max(0.001, deadline - time.perf_counter()))
                )
            except queue.Empty:
                continue
            if event is None:
                result.update(
                    status="error",
                    error="worker exited without a result",
                    error_phase=stage,
                )
                break
            if event.get("event") == "phase":
                stage = event["phase"]
                phase_cpu = event["process_cpu_seconds"]
                result.update(
                    {
                        k: v
                        for k, v in event.items()
                        if k not in {"event", "phase", "process_cpu_seconds"}
                    }
                )
                deadline = time.perf_counter() + (
                    timeout
                    if stage == "integrate"
                    else verify_timeout
                    if stage == "verify"
                    else setup_timeout
                )
            elif event.get("event") == "progress":
                # Diagnostic checkpoints must NEVER extend the phase deadline.
                result.update(
                    {k: v for k, v in event.items() if k == "verification_branches"}
                )
            elif event.get("event") == "done":
                result.update({k: v for k, v in event.items() if k != "event"})
                if result.get("status") not in STATUSES:
                    result.update(status="error", error="invalid worker status")
                if (
                    result.get("status") == "solved"
                    and result.get("verification") != "zero"
                ):
                    result.update(
                        status="error", error="solved without verification certificate"
                    )
                expected = {
                    "numerically_consistent": "numeric_only",
                    "numerically_inconsistent": "numeric_mismatch",
                }
                if result.get("status") in expected and (
                    result.get("verification") != expected[result["status"]]
                    or not result.get("verification_branches")
                ):
                    result.update(
                        status="error", error="numeric status without evidence"
                    )
                try:
                    code = proc.wait(timeout=5)
                    if code:
                        result.update(status="error", error=f"worker exit {code}")
                except subprocess.TimeoutExpired:
                    result.update(status="error", error="worker teardown timeout")
                break
    except (BrokenPipeError, OSError) as exc:
        result.update(status="error", error=f"worker I/O: {exc}", error_phase=stage)
    finally:
        if proc.poll() is None:
            proc.kill()
        proc.wait()
        reader.join(timeout=5)
        proc.stdout.close()
        if not proc.stdin.closed:
            proc.stdin.close()
    if "process_cpu_seconds" not in result:
        result["process_cpu_seconds"] = sampled_cpu
        result["cpu_time_source"] = (
            "OS sample before termination (approximate)"
            if sampled_cpu is not None
            else "unavailable"
        )
    else:
        result["cpu_time_source"] = "worker process_time at final event"
    result.update(
        process_wall_seconds=time.perf_counter() - start, returncode=proc.returncode
    )
    if tail:
        result["worker_output_tail"] = "".join(tail)
    return result


def summarize(records):
    grouped = defaultdict(list)
    for row in records:
        grouped[row["suite"]].append(row)
    summary = {}
    for suite, rows in sorted(grouped.items()):
        counts = Counter(r["status"] for r in rows)
        timed = [r for r in rows if r.get("integration_wall_seconds") is not None]
        solved = [r for r in rows if r["status"] == "solved"]
        summary[suite] = {
            "attempted": len(rows),
            "counts": {s: counts[s] for s in STATUSES},
            "verified_solve_percent": 100 * counts["solved"] / len(rows),
            "mean_integration_wall_seconds_completed": (
                sum(r["integration_wall_seconds"] for r in timed) / len(timed)
                if timed
                else None
            ),
            "mean_integration_cpu_seconds_solved": (
                sum(r["integration_cpu_seconds"] for r in solved) / len(solved)
                if solved
                else None
            ),
            "mean_integration_wall_seconds_solved": (
                sum(r["integration_wall_seconds"] for r in solved) / len(solved)
                if solved
                else None
            ),
            "mean_leaf_size_solved": (
                sum(r["leaf_size"] for r in solved) / len(solved) if solved else None
            ),
            "selected_problem_numbers": sorted(r["number"] for r in rows),
            "errors": dict(Counter(r.get("error", "") for r in rows if r.get("error"))),
        }
    return summary


def positive_float(value):
    f = float(value)
    if not math.isfinite(f) or f <= 0:
        raise argparse.ArgumentTypeError("must be a finite positive number")
    return f


def problem_numbers(text):
    try:
        return sorted({int(v) for v in text.split(",") if v.strip()})
    except ValueError:
        raise argparse.ArgumentTypeError(f"not comma-separated integers: {text!r}")


def wanted(number, args):
    """Whether problem `number` passes the --start/--end/--only row filters."""
    return (
        (args.start is None or number >= args.start)
        and (args.end is None or number <= args.end)
        and (args.only is None or number in args.only)
    )


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument(
        "--suite",
        action="append",
        default=[],
        help="case-sensitive suite-name glob, repeatable; default all archived suites",
    )
    ap.add_argument("--sample", type=int, help="random sample PER suite, not a prefix")
    ap.add_argument("--seed", type=int, default=1729)
    ap.add_argument(
        "--start", type=int, help="only problem numbers >= START (after sampling)"
    )
    ap.add_argument(
        "--end", type=int, help="only problem numbers <= END (after sampling)"
    )
    ap.add_argument(
        "--only",
        type=problem_numbers,
        help="comma-separated problem numbers to run (after sampling)",
    )
    ap.add_argument(
        "--timeout",
        type=positive_float,
        default=180,
        help="integration elapsed cap (seconds)",
    )
    ap.add_argument("--verify-timeout", type=positive_float, default=30)
    ap.add_argument(
        "--setup-timeout",
        type=positive_float,
        default=60,
        help="separate import, parse and result-analysis phase caps",
    )
    ap.add_argument("--jobs", type=int, default=1)
    ap.add_argument("--cache", type=Path, default=CACHE)
    ap.add_argument("--output", type=Path)
    ap.add_argument("--python", type=Path, default=PYTHON)
    ap.add_argument(
        "--background", action="store_true", help="macOS taskpolicy -b for every child"
    )
    ap.add_argument(
        "--list",
        action="store_true",
        help="list cached suite sizes without running integration",
    )
    args = ap.parse_args(argv)
    if args.jobs < 1 or (args.sample is not None and args.sample < 1):
        ap.error("jobs and sample must be positive")
    if args.verify_timeout > 180:
        ap.error("verification cap must be at most the report's 180 seconds")
    if args.background and sys.platform != "darwin":
        ap.error("--background requires macOS taskpolicy; omit it elsewhere")
    import slots  # entry point adds just/ to sys.path

    with slots.allot(args.jobs, label="CAS suite") as granted:
        suites = load(args.cache)
        selected = {
            name: rows
            for name, rows in suites.items()
            if not args.suite or any(fnmatch.fnmatchcase(name, p) for p in args.suite)
        }
        if not selected:
            ap.error("no matching suites; use --list")
        if args.list:
            print(json.dumps({n: len(p) for n, p in selected.items()}, indent=2))
            return
        if not args.python.is_file():
            ap.error(f"worker Python missing: {args.python}; run just build-ext first")
        rng = random.Random(args.seed)
        problems = []
        for name, rows in selected.items():
            # Stable per-suite RNG: adding another suite must not change this sample.
            rng.seed(f"{args.seed}:{name}")
            chosen = (
                rng.sample(rows, min(args.sample, len(rows))) if args.sample else rows
            )
            chosen = [p for p in chosen if wanted(p.number, args)]
            problems.extend(sorted(chosen, key=lambda p: p.number))
        stamp = datetime.now(UTC).strftime("%Y%m%dT%H%M%S%fZ")
        output = args.output or ROOT / "target" / "cas-suite" / f"{stamp}.jsonl"
        output.parent.mkdir(parents=True, exist_ok=True)
        # Exclusive creation prevents silently overwriting expensive benchmark results.
        with output.open("x", encoding="utf-8") as out:
            metadata = {
                "schema_version": 1,
                "edition": EDITION,
                "source_url": URL,
                "archive_sha256": SHA256,
                "harness_files_sha256": {
                    str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
                    for p in sorted(
                        [
                            *WORKER.parent.glob("*.py"),
                            *(ROOT / "just" / "benchmarks").glob("cas_suite*.py"),
                        ]
                    )
                },
                "report": REPORT,
                "git_revision": subprocess.check_output(
                    ["git", "rev-parse", "HEAD"],
                    cwd=ROOT,
                    text=True,
                    encoding="utf-8",
                ).strip(),
                "started_utc": stamp,
                "platform": platform.platform(),
                "machine": platform.machine(),
                "logical_cpu_count": psutil.cpu_count(),
                "memory_bytes": psutil.virtual_memory().total,
                "python": str(args.python.absolute()),
                "harness_python_version": sys.version,
                "seed": args.seed,
                "sample_per_suite": args.sample,
                "row_filter": {"start": args.start, "end": args.end, "only": args.only},
                "timeout_seconds": args.timeout,
                "timeout_basis": "elapsed wall clock, not a CPU-time guarantee",
                "verify_timeout_seconds": args.verify_timeout,
                "setup_timeout_seconds": args.setup_timeout,
                "jobs_requested": args.jobs,
                "jobs_granted": granted,
                "taskpolicy_background": args.background,
                "suite_populations": {n: len(p) for n, p in selected.items()},
            }
            output.with_suffix(".run.json").write_text(
                json.dumps(metadata, indent=2) + "\n",
                encoding="utf-8",
                newline="\n",
            )
            command = [str(args.python), "-u", str(WORKER)]
            if args.background:
                command = ["/usr/sbin/taskpolicy", "-b", *command]
            abort = threading.Event()

            def run(problem):
                with slots.unit():
                    result = supervise(
                        command,
                        {
                            **problem.record(),
                            "verification_seed": f"{args.seed}:{problem.suite}:{problem.number}",
                        },
                        timeout=args.timeout,
                        verify_timeout=args.verify_timeout,
                        setup_timeout=args.setup_timeout,
                        abort=abort,
                    )
                    return {"schema_version": 1, **problem.record(), **result}

            records = []
            with ThreadPoolExecutor(max_workers=min(args.jobs, granted)) as pool:
                futures = [pool.submit(run, p) for p in problems]
                try:
                    for future in as_completed(futures):
                        row = future.result()
                        records.append(row)
                        out.write(json.dumps(row) + "\n")
                        out.flush()
                        print(
                            f"{len(records)}/{len(problems)} {row['suite']}:{row['number']} {row['status']}",
                            flush=True,
                        )
                except BaseException:
                    abort.set()
                    for future in futures:
                        future.cancel()
                    raise
            summary = {"run": metadata, "suites": summarize(records)}
            output.with_suffix(".summary.json").write_text(
                json.dumps(summary, indent=2) + "\n",
                encoding="utf-8",
                newline="\n",
            )
        print(f"Records: {output}\nSummary: {output.with_suffix('.summary.json')}")
