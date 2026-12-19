# /// script
# requires-python = ">=3.12"
# dependencies = ["mpmath>=1.3,<2"]
# ///
"""Paired four-way instruction and (only in a reserved window) wall-time table."""

from __future__ import annotations

import argparse
import contextlib
import hashlib
import json
import os
import platform
import random
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

import slots

from just.benchmarks import release_review, speed_corpora, speed_report, speed_wheels
from just.reference.sympy_adoptions import TEST_EDITS
from just.runtime.portable import group_popen_kwargs, kill_tree

WORKER = ROOT / "just/benchmarks/speed_worker.py"
GUARDS = ROOT / "tests/py/sympy_suite_passing.txt"


def load(path):
    with path.open(encoding="utf-8") as stream:
        for line in stream:
            if line.strip():
                yield json.loads(line)


def probes(argv):
    try:
        result = subprocess.run(
            argv, text=True, capture_output=True, timeout=10, check=False
        )
        return result.stdout.strip() if result.returncode == 0 else None
    except (OSError, subprocess.TimeoutExpired):
        return None


def machine():
    return {
        "os": platform.platform(),
        "architecture": platform.machine(),
        "cpu": probes(["sysctl", "-n", "machdep.cpu.brand_string"]),
        "performance_cores": probes(["sysctl", "-n", "hw.perflevel0.physicalcpu"]),
        "efficiency_cores": probes(["sysctl", "-n", "hw.perflevel1.physicalcpu"]),
        "memory_bytes": probes(["sysctl", "-n", "hw.memsize"]),
        "power": probes(["pmset", "-g", "batt"]),
        "thermal": probes(["pmset", "-g", "therm"]),
        "load_average": tuple(os.getloadavg()) if hasattr(os, "getloadavg") else None,
    }


def build_plan(args):
    rows, inventory = speed_corpora.plans(args.datasets, args.limit, args.corpus)
    groups = defaultdict(list)
    if not args.corpus or "sympy-suite" in args.corpus:
        for line in GUARDS.read_text(encoding="utf-8").splitlines():
            if "::" not in line or line.startswith("#"):
                continue
            file, test = line.strip().split("::", 1)
            if (
                not args.suite_prefix or file.startswith(tuple(args.suite_prefix))
            ) and (args.limit is None or len(groups[file]) < args.limit):
                groups[file].append(test)
        inventory["sympy-suite"] = {
            "selected": sum(map(len, groups.values())),
            "files": len(groups),
        }
    return {
        "rows": rows,
        "suite": dict(groups),
        "inventory": inventory,
        "partial": bool(args.limit is not None or args.corpus or args.suite_prefix),
        "guard_roster_sha256": speed_wheels.digest(GUARDS),
    }


def paired_order(repeat):
    # Matched pairs vary position across repeats without changing seed/work.
    plain = ("sympy-python", "dialect-rust")
    flint = ("sympy-flint", "dialect-flint")
    if repeat % 2:
        plain, flint = plain[::-1], flint[::-1]
    return (plain + flint) if (repeat // 2) % 2 == 0 else (flint + plain)


def jobs(plan, seed):
    rng = random.Random(seed)
    rows = plan["rows"].copy()
    rng.shuffle(rows)
    batch_size = 12
    batches = [
        {"rows": rows[i : i + batch_size]} for i in range(0, len(rows), batch_size)
    ]
    batches.extend(
        {"file": file, "tests": tests} for file, tests in sorted(plan["suite"].items())
    )
    rng.shuffle(batches)
    return batches


def command_output(python, request, config, repeat, warm, timeout):
    env = dict(
        os.environ,
        PYTHONHASHSEED="0",
        BELA_THREADS="1",
        OMP_NUM_THREADS="1",
        RAYON_NUM_THREADS="1",
    )
    for k in ("PYTHONPATH", "BELA_GUARD_PROFILE_DIR", "SYMPY_SUITE_FOCUSED_SLOW"):
        env.pop(k, None)
    if wheel := request.get("wheel"):
        env["PYTHONPATH"] = wheel["root"]
    cmd = [str(python), str(WORKER), config, str(repeat), str(warm), str(timeout)]
    with subprocess.Popen(
        cmd,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
        errors="replace",
        cwd=ROOT,
        env=env,
        **group_popen_kwargs(),
    ) as p:
        size = len(request.get("rows", request.get("tests", [])))
        duration = 45 + size * timeout * (2 if "file" in request else 1)
        timed_out = False
        try:
            stdout, stderr = p.communicate(json.dumps(request), timeout=duration)
        except subprocess.TimeoutExpired:
            kill_tree(p)
            stdout, stderr = p.communicate(timeout=10)
            timed_out = True
        except BaseException:
            kill_tree(p)
            raise
    return stdout, stderr, p.returncode, timed_out


def collect(stdout, stderr, code, timed_out, request, config, repeat):
    results, seen = {}, set()
    events = []
    for line in stdout.splitlines():
        marker, _, data = line.partition(" ")
        if marker == "SPEED":
            event = json.loads(data)
            events.append(event)
            if "id" in event:
                seen.add(event["id"])
        elif marker == "RESULTS":
            results = json.loads(data)
        elif marker == "STARTUP":
            events.append(
                {
                    "event": "guard_startup",
                    "config": config,
                    "repeat": repeat,
                    "file": request["file"],
                    **json.loads(data),
                }
            )
    if "file" in request:
        for event in events:
            if event["event"] == "sample":
                test = event["id"].split("::", 1)[1]
                status = results.get(test, "incomplete")
                edited = not config.startswith("sympy-") and test in TEST_EDITS.get(
                    request["file"], {}
                )
                if status == "pass":
                    # The timed body includes its assertions. A deliberate
                    # correctness adoption (e.g. expecting a held integral)
                    # can pass both guards without timing the same work.
                    event["kind"] = "guard-adoption" if edited else "guard-pass"
                else:
                    event["kind"] = status
                event["check"] = {
                    "status": "guard-pass" if status == "pass" else "undecided",
                    "reason": "reviewed dialect expectation"
                    if edited and status == "pass"
                    else status,
                }
        missing = [
            (
                "sympy-suite",
                f"{request['file']}::{t}",
                results.get(t, results.get("<import>")),
            )
            for t in request["tests"]
        ]
    else:
        missing = [(row["corpus"], row["id"], None) for row in request["rows"]]
    for corpus, ident, diagnostic in missing:
        if ident not in seen:
            events.append(
                {
                    "event": "failure",
                    "config": config,
                    "repeat": repeat,
                    "corpus": corpus,
                    "id": ident,
                    "kind": "timeout" if timed_out else "incomplete",
                    "reason": diagnostic
                    or stderr[-1200:]
                    or f"timing child exited {code}",
                }
            )
    if stderr.strip():
        events.append(
            {
                "event": "stderr",
                "config": config,
                "repeat": repeat,
                "status": code,
                "file": request.get("file"),
                "text": stderr[-4000:],
            }
        )
    return events


@contextlib.contextmanager
def quiet_window(enabled, max_load):
    if not enabled:
        yield
        return
    if hasattr(os, "getpriority") and os.getpriority(os.PRIO_PROCESS, 0) != 0:
        raise RuntimeError("wall-time windows must not be niced")
    if hasattr(os, "getloadavg") and os.getloadavg()[0] > max_load:
        raise RuntimeError("load average still exceeds the quiet-window cap")
    if sys.platform != "darwin":
        yield
        return
    power = machine()["power"]
    if not power or "AC Power" not in power:
        raise RuntimeError("macOS wall time requires mains power")
    with subprocess.Popen(
        ["/usr/bin/caffeinate", "-i", "-w", str(os.getpid())]
    ) as keep_awake:
        try:
            yield
        finally:
            keep_awake.terminate()


def run(args, plan):
    wheels = {
        "dialect-" + v: speed_wheels.verify(args.wheels.resolve(), v)
        for v in ("rust", "flint")
    }
    if wheels["dialect-rust"]["git_sha"] != wheels["dialect-flint"]["git_sha"]:
        raise ValueError("the release wheels must come from the same git revision")
    # Both modes run serially. Only instruction collection can be scheduled
    # under nice; wall mode additionally requires an explicit reservation.
    args.output.mkdir(parents=True, exist_ok=True)
    raw = args.output / (("wall-rerun" if args.rerun_ipc else args.mode) + ".jsonl")
    replay = plan
    if args.rerun_ipc:
        flagged = {row["id"] for row in load(args.output / "ipc-rerun.jsonl")}
        if not flagged:
            raise ValueError("no IPC outliers to rerun")
        replay = {
            **plan,
            "rows": [r for r in plan["rows"] if r["id"] in flagged],
            "suite": {
                file: [test for test in tests if f"{file}::{test}" in flagged]
                for file, tests in plan["suite"].items()
                if any(f"{file}::{test}" in flagged for test in tests)
            },
        }
    indexed = {(r["corpus"], r["id"]): r for r in plan["rows"]}
    cache = {}
    parameters = {
        "mode": args.mode,
        "inventory": plan["inventory"],
        "plan_sha256": hashlib.sha256(
            json.dumps(plan, sort_keys=True).encode()
        ).hexdigest(),
        "guard_roster_sha256": plan["guard_roster_sha256"],
        "harness_sha256": hashlib.sha256(
            b"".join(
                path.read_bytes()
                for path in [
                    Path(__file__),
                    ROOT / "just/benchmarks/release_review.py",
                    ROOT / "bench/sympy_suite.py",
                    ROOT / "bench/_sympy_redirect.py",
                    ROOT / "just/reference/sympy_adoptions.py",
                    *sorted(Path(__file__).parent.glob("speed_*.py")),
                ]
            )
        ).hexdigest(),
        "partial": plan["partial"],
        "repeats": args.repeats,
        "warm_calls": args.warm,
        "seed": args.seed,
        "timeout_seconds": args.timeout,
        "compiled": wheels,
        "python": str(args.python.resolve()),
        "quiet_max_load": args.quiet_max_load,
    }
    if args.mode == "wall":
        baseline = args.output / "instructions.jsonl"
        if args.wall_first:
            # A new main revision can be selected at the start of a reserved
            # wall window. Keep it separate from every older baseline.
            if baseline.exists():
                raise ValueError(
                    "--wall-first needs a separate output without instructions.jsonl"
                )
        else:
            planned, _, measured = speed_report.inputs(baseline)
            if (
                not measured
                or planned is None
                or any(
                    planned.get(k) != parameters[k]
                    for k in ("plan_sha256", "harness_sha256", "compiled", "python")
                )
            ):
                raise ValueError(
                    "complete the paired instruction run on this plan and these wheels before using the wall window"
                )
    with (
        slots.allot(1, "release speed table"),
        quiet_window(args.mode == "wall", args.quiet_max_load),
    ):
        done = set()
        continued = raw.is_file() and args.resume
        if continued:
            with raw.open("r+b") as previous:
                # A kill in the middle of one append can leave a partial
                # final line. Only newline-terminated jobs were committed.
                start = 0
                header = None
                for line in previous:
                    if not line.endswith(b"\n"):
                        previous.truncate(start)
                        break
                    start += len(line)
                    row = json.loads(line)
                    if row["event"] == "manifest":
                        header = row
                    elif row["event"] == "job":
                        done.add(row["key"])
                    elif row["event"] == "finished":
                        raise ValueError("this collection already finished")
                if not header or any(header.get(k) != v for k, v in parameters.items()):
                    raise ValueError(
                        "resume changed the plan, build, or measurement parameters"
                    )
        with raw.open("a" if continued else "x", encoding="utf-8") as stream:

            def emit(event):
                stream.write(json.dumps(event, sort_keys=True) + "\n")
                stream.flush()

            if not continued:
                emit(
                    {
                        "event": "manifest",
                        "machine": machine(),
                        "quiet_window": args.wall_window,
                        **parameters,
                    }
                )
            emit(
                {
                    "event": "window",
                    "machine": machine(),
                    "quiet_window": args.wall_window,
                }
            )
            completed_now = 0
            for repeat in range(args.repeats):
                for number, job in enumerate(jobs(replay, args.seed + repeat)):
                    job_key = f"{repeat}:{number}"
                    if job_key in done:
                        continue
                    if args.job_budget is not None and completed_now >= args.job_budget:
                        emit(
                            {
                                "event": "paused",
                                "machine": machine(),
                                "reason": "job budget reached",
                            }
                        )
                        return raw
                    events = []
                    for config in paired_order(repeat):
                        request = dict(job)
                        if config in wheels:
                            request["wheel"] = wheels[config]
                        data = command_output(
                            args.python,
                            request,
                            config,
                            repeat,
                            args.warm,
                            args.timeout,
                        )
                        for event in collect(*data, request, config, repeat):
                            if (
                                event["event"] == "sample"
                                and event["corpus"] != "sympy-suite"
                            ):
                                key = (event["corpus"], event["id"])
                                answer = (
                                    key,
                                    event["kind"],
                                    json.dumps(event["output"], sort_keys=True),
                                )
                                if answer not in cache:
                                    cache[answer] = release_review.corroborate(
                                        indexed[key], event["kind"], event["output"]
                                    )
                                event["check"] = cache[answer]
                            events.append(event)
                    # Commit a whole four-way pair together. On interruption
                    # no already written configurations have to be counted twice.
                    emit({"event": "job", "key": job_key, "samples": events})
                    completed_now += 1
            emit({"event": "finished", "machine": machine()})
    return raw


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--datasets", type=Path, default=ROOT.parent / "datasets")
    p.add_argument("--wheels", type=Path, default=ROOT / "target/release-speed/wheels")
    p.add_argument("--output", type=Path, default=ROOT / "target/release-speed")
    p.add_argument("--python", type=Path, default=speed_wheels.DEFAULT_PYTHON)
    p.add_argument("--plan-only", action="store_true")
    p.add_argument("--plan", type=Path, help="reuse a saved timing plan unchanged")
    p.add_argument(
        "--limit",
        type=int,
        help="smoke only: maximum rows per corpus / tests per upstream file",
    )
    p.add_argument("--corpus", action="append", default=[])
    p.add_argument("--suite-prefix", action="append", default=[])
    p.add_argument("--seed", type=int, default=260112)
    p.add_argument("--repeats", type=int, default=4)
    p.add_argument("--warm", type=int, default=3)
    p.add_argument("--timeout", type=int, default=40)
    p.add_argument("--mode", choices=("instructions", "wall"), default="instructions")
    p.add_argument("--wall-window", help="the maintainer-approved window reference")
    p.add_argument(
        "--wall-first",
        action="store_true",
        help="collect a new pause-SHA cohort in a separate output before its instruction baseline",
    )
    p.add_argument("--quiet-max-load", type=float, default=2.0)
    p.add_argument("--report-only", action="store_true")
    p.add_argument(
        "--resume",
        action="store_true",
        help="continue with the same --plan and release artifacts",
    )
    p.add_argument(
        "--job-budget",
        type=int,
        help="complete at most this many four-way paired jobs then stop cleanly",
    )
    p.add_argument(
        "--rerun-ipc",
        action="store_true",
        help="rerun flagged wall items in a reserved window using the same --plan",
    )
    p.add_argument(
        "--explanations",
        type=Path,
        help="JSON keyed by displayed row, with tracker references and explanations",
    )
    args = p.parse_args()
    args.output = args.output.resolve()
    if args.report_only:
        return speed_report.write(args.output, args.explanations)
    if (
        args.repeats < 1
        or args.warm < 1
        or args.timeout < 1
        or (args.limit is not None and args.limit < 1)
    ):
        p.error("repeats, warm calls, limits, and timeouts must be positive")
    if args.job_budget is not None and args.job_budget < 1:
        p.error("--job-budget must be positive")
    if args.resume and not args.plan:
        p.error("--resume needs the original saved --plan")
    if args.rerun_ipc and (args.mode != "wall" or not args.plan or args.plan_only):
        p.error("--rerun-ipc needs --mode wall and the original saved --plan")
    if args.wall_first and (args.mode != "wall" or not args.plan or args.plan_only):
        p.error("--wall-first needs --mode wall and a saved --plan")
    if args.mode == "wall" and not args.wall_window and not args.plan_only:
        p.error(
            "do not start wall-time collection without the maintainer's reserved window"
        )
    if args.plan:
        if args.limit is not None or args.corpus or args.suite_prefix:
            p.error("--plan is an exact replay and cannot take scope overrides")
        plan = json.loads(args.plan.read_text(encoding="utf-8"))
    else:
        with slots.allot(1, "prepare safe release speed inputs"):
            plan = build_plan(args)
        args.output.mkdir(parents=True, exist_ok=True)
        (args.output / "plan.json").write_text(
            json.dumps(plan, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )
    if args.plan_only:
        print(json.dumps(plan["inventory"], indent=2, sort_keys=True))
        return 0
    run(args, plan)
    return speed_report.write(args.output, args.explanations)


if __name__ == "__main__":
    raise SystemExit(main())
