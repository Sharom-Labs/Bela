"""Resume a fast-test pass while isolating a timed-out or crashed test."""

from __future__ import annotations

import hashlib
import json
import os
import platform
import subprocess
import sys
import tempfile
import time
from collections import defaultdict
from pathlib import Path

from _items import HERE, OUT, ROOT, _env
from _test_attribution import COUNTER_SCHEMA

from just.realworld._sandbox import _footprint_reader

sys.path.insert(0, str(ROOT / "just"))
import slots

MEMORY_CAP = 4 << 30


def _memory_sampler():
    if sys.platform != "linux":
        return _footprint_reader()
    page_size = os.sysconf("SC_PAGE_SIZE")

    def resident_bytes(pid):
        try:
            pages = Path(f"/proc/{pid}/statm").read_text(encoding="ascii").split()[1]
            return int(pages) * page_size
        except (OSError, ValueError, IndexError):
            return None  # worker exited during the sample or /proc is unavailable

    return resident_bytes


def _drain(process, journal, timeout, startup_timeout, sample, memory_bytes):
    """Yield complete checkpoints, or the reason for a missing checkpoint."""
    deadline = time.monotonic() + startup_timeout
    with journal.open(encoding="utf-8") as stream:
        while True:
            done = process.poll()
            offset = stream.tell()
            line = stream.readline()
            if line.endswith("\n"):
                event = json.loads(line)
                deadline = time.monotonic() + timeout
                yield event
                continue
            stream.seek(offset)
            if done is not None:
                yield {"event": "interrupted", "status": "crash", "returncode": done}
                return
            if time.monotonic() >= deadline:
                yield {"event": "interrupted", "status": "timeout"}
                return
            resident = sample(process.pid) if sample is not None else None
            if resident is not None and resident > memory_bytes:
                # This is a whole-worker sample, not the timed body's peak.
                yield {
                    "event": "interrupted",
                    "status": "memory",
                    "kill_sample_bytes": resident,
                }
                return
            time.sleep(0.02)


def measure(
    python,
    engine,
    relative,
    tests,
    *,
    timeout,
    startup_timeout=60,
    memory_bytes=MEMORY_CAP,
):
    """Do not rerun a completed test or share state with an interrupted test."""
    names = list(tests)
    next_test = 0
    sample = _memory_sampler()
    # The worker is sequential, so it uses the command's inherited slot.
    with (
        slots.allot(1, "fast upstream test batch"),
        tempfile.TemporaryDirectory(prefix="slow-test-batch-") as directory,
    ):
        directory = Path(directory)
        selection, journal = directory / "selection.json", directory / "journal.jsonl"
        while next_test < len(names):
            selection.write_text(json.dumps(names[next_test:]), encoding="utf-8")
            journal.write_text("", encoding="utf-8")
            argv = [
                str(python),
                "-B",
                str(HERE / "_test_batch_worker.py"),
                engine,
                relative,
                str(selection),
                str(journal),
            ]
            with (
                subprocess.Popen(
                    argv,
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    env=slots.environment(
                        1,
                        {
                            **os.environ,
                            "PYTHONHASHSEED": "0",
                            "SYMPY_GROUND_TYPES": "flint",
                        },
                    ),
                ) as process,
            ):
                metadata = {}
                try:
                    for row in _drain(
                        process, journal, timeout, startup_timeout, sample, memory_bytes
                    ):
                        event = row.pop("event")
                        if event == "ready":
                            metadata = row
                            continue
                        name = names[next_test]
                        if event == "result" and row.pop("name") != name:
                            raise RuntimeError(
                                "test batch returned an out-of-order checkpoint"
                            )
                        next_test += 1
                        ident = f"sympy-test:{relative}::{name}"
                        yield {
                            "id": ident,
                            "engine": engine,
                            "limit_s": timeout,
                            "memory_limit_bytes": memory_bytes
                            if sample is not None
                            else None,
                            "counter_schema": COUNTER_SCHEMA,
                            **metadata,
                            **row,
                        }
                        if event == "interrupted" or next_test == len(names):
                            break
                finally:
                    if process.poll() is None:
                        process.kill()


def run(args):
    if not 0 < args.timeout < float("inf"):
        raise SystemExit("--timeout must be positive and finite")
    if not 0 < args.memory_gb < float("inf"):
        raise SystemExit("--memory-gb must be positive and finite")
    memory_bytes = max(1, int(args.memory_gb * (1 << 30)))
    metadata = _env.require_checkout(args.python)
    commit = metadata["source_commit"]
    packages = sorted(p for p in metadata["packages"] if not p.startswith("sympy_bela=="))
    sympy_version = next(
        p.removeprefix("sympy==") for p in packages if p.startswith("sympy==")
    )
    provenance = [sys.platform, platform.machine(), "flint", packages]
    environment = hashlib.sha256(json.dumps(provenance).encode()).hexdigest()
    ids = dict.fromkeys(
        line.strip() for line in args.ids_file.read_text(encoding="utf-8").splitlines()
    )
    out = args.output or OUT / "tests/fast-runs.jsonl"
    out.parent.mkdir(parents=True, exist_ok=True)
    seen = set()
    if out.exists():
        with out.open(encoding="utf-8") as stream:
            for line in stream:
                if not line.strip():
                    continue
                row = json.loads(line)
                if (
                    row.get("engine"),
                    row.get("counter_schema"),
                    row.get("environment"),
                ) != (args.engine, COUNTER_SCHEMA, environment):
                    continue
                if (
                    row.get("limit_s", 0) < args.timeout
                    and row.get("status") == "timeout"
                ):
                    continue
                if (
                    row.get("status") == "memory"
                    and row["memory_limit_bytes"] < memory_bytes
                ):
                    continue
                if (
                    args.engine == "sympy_bela"
                    and row.get("bela_source_commit") != commit
                ):
                    continue
                seen.add(row["id"])
    batches = defaultdict(list)
    for ident in ids:
        if not ident or ident.startswith("#") or ident in seen:
            continue
        relative, sep, test = ident.removeprefix("sympy-test:").partition("::")
        path = Path(relative)
        if (
            not ident.startswith("sympy-test:")
            or not sep
            or not test
            or path.is_absolute()
            or ".." in path.parts
        ):
            raise SystemExit(f"Invalid SymPy test id: {ident}")
        batches[relative].append(test)
    with out.open("a", encoding="utf-8") as stream:
        for relative, tests in batches.items():
            for row in measure(
                args.python,
                args.engine,
                relative,
                tests,
                timeout=args.timeout,
                memory_bytes=memory_bytes,
            ):
                if _env.require_checkout(args.python) != metadata:
                    raise SystemExit(
                        "The checkout environment changed during a benchmark pass; restart it."
                    )
                if (
                    row.get("ground_types", "flint") != "flint"
                    or row.get("sympy_version", sympy_version) != sympy_version
                ):
                    raise SystemExit(
                        "Benchmark worker did not use the recorded SymPy/flint environment."
                    )
                row.setdefault("sympy_version", sympy_version)
                row["environment"] = environment
                row["bela_source_commit"] = (
                    commit if args.engine == "sympy_bela" else None
                )
                print(json.dumps(row, sort_keys=True), file=stream, flush=True)
