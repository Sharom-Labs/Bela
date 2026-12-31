# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Replay immutable, independently checked historical cases on the installed build."""

import argparse
import json
import os
import queue
import subprocess
import sys
import threading
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor, as_completed
from contextlib import nullcontext
from functools import lru_cache
from io import BytesIO
from pathlib import Path
from time import monotonic

if __package__:
    from .import_rows import DATA, identifier
else:
    from import_rows import DATA, identifier

WORKER = Path(__file__).with_name("worker.py")
ADAPTERS = WORKER.with_name("adapters")
DOMAIN_AUDITS = json.loads((DATA / "domain-audits.json").read_text(encoding="utf-8"))
GATE_FIRST_PASS_SECONDS = 285
ROW_SECONDS = 20
STARTUP_SECONDS = 30


@lru_cache(maxsize=1)
def index_corpus(files):
    """Validate an exact byte snapshot once; retain offsets, not mutable rows."""
    locations, full, gate = {}, [], []
    for family, payload in files:
        active = {}
        superseded = set()
        lines = BytesIO(payload)
        start = 0
        for line in lines:
            stop = lines.tell()
            text = line.decode("utf-8")
            if not text.strip():
                start = stop
                continue
            row = json.loads(text)
            key = row["id"]
            previous = row.get("supersedes")
            case = row["case"]
            identity = (
                case if previous is None else {"case": case, "supersedes": previous}
            )
            if key != identifier(family, identity, row["backend"]) or key in locations:
                raise ValueError(f"invalid or duplicate corpus id: {key}")
            if previous is not None:
                old = active.get(previous)
                if (
                    old is None
                    or previous in superseded
                    or any(old[k] != row[k] for k in ("case", "backend", "gate"))
                    or not row.get("certificate")
                ):
                    raise ValueError(f"invalid corpus supersession: {key}")
                superseded.add(previous)
            locations[key] = (family, payload, start, stop)
            active[key] = row
            start = stop
        for key, row in active.items():
            if key not in superseded:
                full.append(key)
                if row["gate"]:
                    gate.append(key)
    return locations, full, gate


def corpus(tier, family=None, row_id=None):
    # Only top-level families replay; rows moved to DATA / "retired" do not.
    files = tuple(
        (path.stem, path.read_bytes())
        for path in sorted(DATA.glob("*.jsonl"))
        if not family or path.stem == family
    )
    locations, full, gate = index_corpus(files)
    if row_id:
        selected = (row_id,) if row_id in locations else ()
    else:
        selected = full if tier == "full" else gate
    for key in selected:
        family, payload, start, stop = locations[key]
        yield json.loads(payload[start:stop].decode("utf-8")) | {"family": family}


class Worker:
    def __init__(self, family, backend, timeout, *, audit_extension=None):
        self.inbox = queue.Queue()
        env = os.environ.copy()
        env.pop("BELA_HUNT_EXTENSION", None)
        env.pop("BELA_AUDIT19_EXTENSION", None)
        if audit_extension is not None:
            if family != "audit19":
                raise ValueError(
                    "extension selection is only for audit19 baseline runs"
                )
            env["BELA_AUDIT19_EXTENSION"] = str(audit_extension)
        env.update(SYMPY_GROUND_TYPES="python", PYTHONHASHSEED="0", PYTHONUTF8="1")
        self.process = subprocess.Popen(
            [sys.executable, str(WORKER), family, backend],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            env=env,
        )
        self.reader = threading.Thread(target=self.read, daemon=True)
        self.reader.start()
        try:
            if self.inbox.get(timeout=timeout) != "ready":
                raise EOFError("worker failed to start")
        except (EOFError, queue.Empty):
            self.close()
            raise

    def read(self):
        for line in self.process.stdout:
            self.inbox.put(line.strip())
        self.inbox.put(None)

    def close(self):
        try:
            try:
                self.process.stdin.close()
            except BrokenPipeError:
                pass
            self.process.wait(timeout=2)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
        finally:
            self.reader.join(timeout=2)
            self.process.stdout.close()

    def replay(self, row, deadline):
        self.process.stdin.write(json.dumps(row["case"]) + "\n")
        self.process.stdin.flush()
        while (remaining := deadline - monotonic()) > 0:
            line = self.inbox.get(timeout=remaining)
            if line is None:
                raise EOFError("worker exited")
            try:
                return json.loads(line)
            except ValueError:
                continue
        raise queue.Empty


def accepted(row, got):
    status = got.get("status", got.get("verdict", got.get("outcome")))
    if row.get("family") == "strict_parity" and row["status"] == "reviewed-adoption":
        # Retain and verify the historical reference observation as well as
        # the reviewed correction. An arbitrary mismatch never passes.
        return (
            status == "parity-mismatch"
            and got.get("reference") == row["case"]["expected"]
            and got.get("strict") == row["corrected"]
        )
    if (
        row.get("family") == "fuzz_differential"
        and row["status"] == "reviewed-adoption"
    ):
        # This adapter replays only bela; the superseded case preserves
        # the original SymPy observation without requiring us to copy it.
        return (
            status == "mismatch"
            and got.get("expected") == row["case"]["expected"]
            and got.get("value") == row["corrected"]
        )
    if row.get("family") == "adversarial" and row["status"] == "reviewed-adoption":
        # The certificate proves this one answer, whose form the checker
        # can't prove. Any other answer has to pass the checker.
        return status == "proven-by-exact-check" or (
            status == "unknown" and got.get("value") == row["corrected"]
        )
    if (audit := DOMAIN_AUDITS.get(row["id"])) is not None:
        return (
            status == "outside-domain"
            and isinstance(got.get("detail"), dict)
            and got["detail"].get("reason") == audit["reason"]
        )
    if (
        row.get("family") == "audit19"
        and row["status"] == "declined"
        and row["case"]["model"]
        in {"rational_int", "log_int", "linear_set", "telescoping", "product"}
    ):
        # Audit 20 promoted these declines. Require the same historical
        # oracle to verify every fiber; a return to declining is a failure.
        return status == "correct-with-conditions" and got.get("failures") == []
    return status == row["status"] or (
        row["status"] == "enclosed" and status == "exact"
    )


def normalize_timeout(row, got):
    # The Driver's protocol markers aren't strings rendered from a result.
    # A timeout on any leg is not a parity or checker verdict.
    fields = {
        "strict_parity": ("reference", "strict"),
        "adversarial": ("value", "detail"),
    }.get(row["family"], ())
    if any(got.get(key) == ["timeout"] for key in fields):
        return got | {"status": "timeout"}
    return got


def shard(group, deadline):
    failures = []
    worker = None
    try:
        for index, row in enumerate(group):
            now = monotonic()
            if deadline is not None and now >= deadline:
                failures.extend(
                    (remaining, {"status": "tier-budget-exhausted"})
                    for remaining in group[index:]
                )
                break
            try:
                if worker is None:
                    startup = STARTUP_SECONDS
                    if deadline is not None:
                        startup = min(startup, deadline - now)
                    worker = Worker(row["family"], row["backend"], startup)
                row_deadline = monotonic() + ROW_SECONDS
                if deadline is not None:
                    row_deadline = min(deadline, row_deadline)
                got = normalize_timeout(row, worker.replay(row, row_deadline))
            except (EOFError, OSError, queue.Empty) as exc:
                if worker is not None:
                    worker.close()
                    worker = None
                got = {
                    "status": "timeout"
                    if isinstance(exc, queue.Empty)
                    else "worker-exit",
                    "detail": str(exc),
                }
            if got.get("status") == "timeout" or not accepted(row, got):
                failures.append((row, got))
    finally:
        if worker is not None:
            worker.close()
    return failures


def retry_timeouts(failures):
    final = []
    for row, got in failures:
        if got.get("status") == "timeout":
            # Single row, separate startup allowance, fresh adapter and inner
            # driver. Do not inherit the first pass's remaining tier budget.
            final.extend(shard([row], deadline=None))
        else:
            final.append((row, got))
    return final


def replay_groups(selected):
    groups = defaultdict(list)
    for row in selected:
        groups[row["family"], row["backend"]].append(row)
    return [
        group[i : i + 512]
        for group in groups.values()
        for i in range(0, len(group), 512)
    ]


def gate_batches(size):
    """Balance replay by row count without restarting any adapter group."""
    batches = [[] for _ in range(size)]
    weights = [0] * size
    for group in sorted(replay_groups(corpus("gate")), key=len, reverse=True):
        i = min(range(size), key=weights.__getitem__)
        batches[i].append(group)
        weights[i] += len(group)
    return batches


def replay_batch(groups):
    start = monotonic()
    deadline = start + GATE_FIRST_PASS_SECONDS
    failures = retry_timeouts(
        [failure for group in groups for failure in shard(group, deadline)]
    )
    return sum(map(len, groups)), monotonic() - start, failures


def replay(tier, jobs=1, family=None, row_id=None, progress=None):
    start = monotonic()
    chunks = replay_groups(corpus(tier, family, row_id))
    count = sum(map(len, chunks))
    if not count:
        raise ValueError("no replay rows selected")
    deadline = start + (GATE_FIRST_PASS_SECONDS if tier == "gate" else 7200)
    completed = []
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        tasks = {
            pool.submit(shard, g, deadline): g
            for g in sorted(
                chunks, key=lambda g: (g[0]["family"] == "adversarial", -len(g))
            )
        }
        for future in as_completed(tasks):
            completed.append((tasks[future], future.result()))
    failures = []
    for group, batch in completed:
        batch = retry_timeouts(batch)
        failures.extend(batch)
        if progress:
            progress(group[0]["family"], len(group), batch)
    return count, monotonic() - start, failures


def expected(row):
    if (audit := DOMAIN_AUDITS.get(row["id"])) is not None:
        return f"outside-domain — {audit['reason']} (review {audit['review']})"
    return f"{row['status']} — {row['certificate']}"


def report(failures):
    # Keep a minimal saved input per family and failure kind, so a timeout
    # can't hide a real verdict (or vice versa).
    smallest = {}
    for row, got in sorted(
        failures, key=lambda item: (len(json.dumps(item[0]["case"])), item[0]["id"])
    ):
        smallest.setdefault((row["family"], got.get("status") == "timeout"), (row, got))
    return "\n".join(
        f"{family} [{row['backend']}] {row['id']}{' (timeout after retry)' if timed_out else ''}\n"
        f"input: {json.dumps(row['case'])}\nexpected certificate: {expected(row)}\n"
        f"got: {json.dumps(got)[:1000]}\nreplay: just hunt-replay --id {row['id']}"
        for (family, timed_out), (row, got) in sorted(smallest.items())
    )


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--tier", choices=("gate", "full"), default="gate")
    p.add_argument("--family")
    p.add_argument("--id")
    p.add_argument("--failure-log", type=Path)
    a = p.parse_args()
    jobs = min(4, int(os.environ.get("BELA_SLOTS", "1")))

    def progress(family, count, failures):
        if a.tier == "full":
            print(f"{family}: {count} selected, {len(failures)} failures", flush=True)
        if sink:
            for row, got in failures:
                sink.write(json.dumps({"row": row, "got": got}) + "\n")
            sink.flush()

    with (
        a.failure_log.open("w", encoding="utf-8")
        if a.failure_log
        else nullcontext() as sink
    ):
        n, elapsed, fails = replay(a.tier, jobs, a.family, a.id, progress)
    print(
        f"hunt replay {a.tier}: {n} rows selected; {len(fails)} failures; {elapsed:.2f}s on {jobs} slots"
    )
    if fails:
        print(report(fails), file=sys.stderr)
    return int(bool(fails))


if __name__ == "__main__":
    raise SystemExit(main())
