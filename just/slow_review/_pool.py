"""Shared screening pool: one fresh process per (item, engine), resumable.

Each job is run with a wall-clock limit; results are appended to a JSONL file
keyed by item id and engine, so an interrupted pass resumes where it stopped.
New jobs wait while a merge gate or a heavy build holds the machine.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from threading import Lock

from _items import ENV_PYTHON, ROOT, _env


def gate_busy():
    """A merge gate is running. Lane builds don't pause screening: retired
    instructions barely move under contention, and low-IPC samples are
    rerun in the paired pass."""
    sys.path[:0] = [str(ROOT), str(ROOT / "just")]
    try:
        import slots

        if slots.priority_pending():
            return "merge gate (priority slots or gate lock)"
    except Exception:  # noqa: BLE001 - fall back to the process check alone
        pass
    if sys.platform == "win32":
        return None
    probe = subprocess.run(["pgrep", "-lf", "pre_gate.py"], capture_output=True, text=True)
    # macOS pgrep can list itself; count only other processes.
    others = [
        line for line in probe.stdout.splitlines()
        if line.split()[1:2] and not line.split()[1].endswith("pgrep")
    ]
    return "pre_gate.py running" if others else None


def wait_for_quiet(log):
    while reason := gate_busy():
        log(f"paused: {reason}")
        time.sleep(60)


CAP = 3  # concurrent CAS processes of this review, machine-wide
CAP_DURING_GATE = 2
_launch = Lock()


def _count(pattern: str) -> int:
    probe = subprocess.run(["pgrep", "-lf", pattern], capture_output=True, text=True)
    return sum(1 for line in probe.stdout.splitlines()
               if line.split()[1:2] and not line.split()[1].endswith("pgrep"))


def running_workers() -> int:
    """This review's CAS processes: worker scripts plus real-world runners
    (each runs one sandboxed item at a time); the uv wrapper is not counted."""
    here = str(ROOT)
    workers = _count(f"{here}/just/slow_review/_[a-z]+_worker.py")
    runners = _count(f"python {here}/just/realworld/realworld.py run")
    return workers + runners


def done_keys(path: Path, *, commit=None):
    keys = set()
    if path.exists():
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.strip():
                row = json.loads(line)
                if commit is None or row.get("bela_source_commit") == commit:
                    keys.add((row["id"], row["engine"]))
    return keys


def run_job(argv, timeout, out_path: Path):
    """Record the build used by a worker even when it crashes or times out."""
    python = Path(argv[0])
    commit = _env.require_checkout(python)["source_commit"]
    result = _run_job(argv, timeout, out_path)
    if _env.require_checkout(python)["source_commit"] != commit:
        raise SystemExit("The bela environment changed during a slow-review run; restart the run.")
    return {**result, "bela_source_commit": commit}


def _run_job(argv, timeout, out_path: Path):
    _launch.acquire()
    try:
        while True:
            cap = CAP_DURING_GATE if gate_busy() else CAP
            # A post-screening coordinator keeps one slot for its runner.
            if _count(f"{ROOT}/just/slow_review/slow_review.py posts"):
                cap -= 1
            if running_workers() < cap:
                break
            time.sleep(2)
        start = time.perf_counter()
        proc = subprocess.Popen(argv, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
        time.sleep(0.2)  # let the process appear before the next count
    finally:
        _launch.release()
    try:
        _, stderr = proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.communicate()
        if out_path.exists():  # timed work finished; a later check ran over
            record = json.loads(out_path.read_text(encoding="utf-8"))
            out_path.unlink()
            record["post_check"] = "timeout"
            return record
        return {"status": "timeout", "wall_ns": int(timeout * 1e9), "limit_s": timeout}
    if out_path.exists():
        record = json.loads(out_path.read_text(encoding="utf-8"))
        out_path.unlink()
        return record
    return {
        "status": "crash",
        "returncode": proc.returncode,
        "stderr_tail": (stderr or "")[-1500:],
        "process_wall_ns": int((time.perf_counter() - start) * 1e9),
    }


def screen(jobs, results: Path, *, workers: int, timeout: float, niceness: int):
    """jobs: list of (id, engine, argv_builder(out_path) -> argv)."""
    if niceness and hasattr(os, "nice"):
        os.nice(niceness)
    results.parent.mkdir(parents=True, exist_ok=True)
    commit = _env.require_checkout(ENV_PYTHON)["source_commit"]
    finished = done_keys(results, commit=commit)
    pending = [j for j in jobs if (j[0], j[1]) not in finished]
    lock = Lock()
    scratch = Path(tempfile.mkdtemp(prefix="slow-review-"))
    total = len(pending)
    counter = [0]

    def log(message):
        print(message, file=sys.stderr, flush=True)

    def one(job):
        ident, engine, build = job
        wait_for_quiet(log)
        while (results.parent / "HOLD").exists():  # operator pause, e.g. to give posts the slots
            time.sleep(10)
        out = scratch / f"{abs(hash((ident, engine)))}.json"
        record = run_job(build(out), timeout, out)
        record.update(id=ident, engine=engine, limit_s=timeout)
        with lock:
            with results.open("a", encoding="utf-8") as stream:
                stream.write(json.dumps(record, sort_keys=True) + "\n")
            counter[0] += 1
            secs = (record.get("wall_ns") or 0) / 1e9
            log(f"[{counter[0]}/{total}] {engine:6} {record['status']:10} {secs:7.2f}s {ident}")

    with ThreadPoolExecutor(max_workers=workers) as pool:
        list(pool.map(one, pending))
