# /// script
# requires-python = ">=3.12"
# ///
"""Run bounded nightly Python shards locally or on a CI runner."""

import argparse
import json
import math
import os
import signal
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "just"))

import slots

from just.checks.gate_record import atomic_json
from just.gate.nightly_impact import inventory
from just.runtime.portable import group_popen_kwargs, kill_tree

PYTEST = ["uv", "run", "--no-sync", "just/testing/test_python.py"]
PLUGIN = ["-p", "just.gate.nightly_inventory"]
POLL_SECONDS = 1.0


def attempt(command, env, until):
    """Stop the process group before yielding any checkout or slot ownership."""
    with subprocess.Popen(command, env=env, cwd=ROOT, **group_popen_kwargs()) as child:
        try:
            while True:
                if slots.priority_pending():
                    return "yielded-to-gate", None
                remaining = until - time.time()
                if remaining <= 0:
                    return "budget-exhausted", None
                try:
                    return "exited", child.wait(timeout=min(POLL_SECONDS, remaining))
                except subprocess.TimeoutExpired:
                    continue
        finally:
            kill_tree(child)
            child.wait()


def file_of(node):
    return node.split("::", 1)[0]


def partition(nodes, count, costs):
    """Balance measured costs where available; never split a test module."""
    counts = Counter(map(file_of, nodes))
    jobs = [(0.0, []) for _ in range(count)]
    weights = {
        path: max(costs.get(path, 0), size * 0.05, 1) for path, size in counts.items()
    }
    for path in sorted(counts, key=lambda p: (-weights[p], p)):
        i = min(range(count), key=lambda i: (jobs[i][0], i))
        weight, files = jobs[i]
        files.append(path)
        jobs[i] = (weight + weights[path], files)
    return [sorted(files) for _, files in jobs if files]


class Nightly:
    def __init__(self, directory, seconds):
        self.directory = directory.resolve()
        # Do not let an interrupted retry expose a previous complete receipt.
        self.directory.mkdir(parents=True, exist_ok=False)
        self.until = time.time() + seconds
        self.env = {
            **os.environ,
            "BELA_SLOTS_PRIORITY": "0",
            "BELA_SLOTS_BUILD_PRIORITY": "0",
            "BELA_BUILD_PRIORITY": "0",
        }
        self.stages = {}
        self.python_scope = None
        self.expected = None
        self.finished = set()
        self.active_journal = None
        self.skipped = set()
        self.failures = set()

    def read_journal(self):
        # Claim only flushed teardown reports from a stopped attempt.
        finished, skipped_nodes = set(), set()
        if self.active_journal and self.active_journal.is_file():
            with self.active_journal.open(encoding="utf-8") as stream:
                for line in stream:
                    if line.endswith("\n"):
                        node, skipped = json.loads(line)
                        if node in self.expected:
                            finished.add(node)
                            if skipped:
                                skipped_nodes.add(node)
        return finished, skipped_nodes

    def report(self):
        journal_finished, journal_skipped = self.read_journal()
        finished = self.finished | journal_finished
        missing = None if self.expected is None else sorted(self.expected - finished)
        atomic_json(
            self.directory / "summary.json",
            {
                "stages": self.stages,
                "python_scope": self.python_scope,
                "expected_python": None
                if self.expected is None
                else len(self.expected),
                "finished_python": len(finished),
                "unfinished_or_unconfirmed_python": missing,
                "pytest_skips": sorted(self.skipped | journal_skipped),
            },
        )
        print(
            f"Nightly: {len(finished)} Python cases confirmed finished; "
            + (
                "collection not yet known"
                if missing is None
                else f"{len(missing)} not run, unfinished or unconfirmed"
            )
            + f"; see {self.directory / 'summary.json'}",
            flush=True,
        )

    def stage(self, name, command, env=None, *, reset=None):
        state = self.stages[name] = {"state": "queued", "yields": 0, "returncode": None}
        while time.time() < self.until:
            if slots.priority_pending():
                state["state"] = "waiting-for-gate"
                self.report()
                while time.time() < self.until and slots.priority_pending():
                    time.sleep(min(POLL_SECONDS, max(0, self.until - time.time())))
                continue
            if reset:
                reset.unlink(missing_ok=True)
            if self.active_journal:
                self.active_journal.unlink(missing_ok=True)
            state["state"] = "running"
            self.report()
            started = time.monotonic()
            result, status = attempt(command, env or self.env, self.until)
            print(
                f"Nightly {name}: {result} after {time.monotonic() - started:.1f}s",
                flush=True,
            )
            state.update(state=result, returncode=status)
            if result != "yielded-to-gate":
                self.report()
                return status if status is not None else 124
            state["yields"] += 1
            self.report()
        state["state"] = "budget-exhausted"
        self.report()
        return 124

    def python(self, paths, shards):
        self.python_scope = paths or ["tests/py"]
        collect = self.directory / "collection.json"
        code = self.stage(
            "collection",
            [*PYTEST, "--slow", "--collect-only", "-qq", *PLUGIN, *paths],
            {**self.env, "BELA_NIGHTLY_INVENTORY": str(collect)},
            reset=collect,
        )
        data = inventory(collect)
        if code or not data or not data["collected"]:
            return code or 2
        nodes = data["collected"]
        self.expected = set(nodes)
        if len(nodes) != len(self.expected):
            return 2
        costs = {}
        try:
            # Warm runner history is an ordering hint only.
            history = json.loads(
                (ROOT / "target/test-durations.json").read_text(encoding="utf-8")
            )
            costs = {
                path: seconds
                for path, seconds in history["files"].items()
                if isinstance(seconds, (float, int)) and math.isfinite(seconds)
            }
        except (OSError, KeyError, ValueError, AttributeError):
            pass
        plan = partition(nodes, shards, costs)
        atomic_json(self.directory / "shards.json", plan)
        for i in range(len(plan)):
            self.stages[f"python-{i}"] = {"state": "not-started"}
        module_nodes = {}
        for node in nodes:
            module_nodes.setdefault(file_of(node), set()).add(node)
        result = 0
        inventories_complete = True
        for i, files in enumerate(plan):
            if time.time() >= self.until:
                inventories_complete = False
                result = 124
                break
            name = f"python-{i}"
            out = self.directory / f"{name}.json"
            args = self.directory / f"{name}.args"
            args.write_text("\n".join(files) + "\n", encoding="utf-8")
            self.active_journal = out.with_suffix(".jsonl")
            self.active_journal.unlink(missing_ok=True)
            env = {
                **self.env,
                "BELA_NIGHTLY_INVENTORY": str(out),
                "BELA_NIGHTLY_JOURNAL": str(self.active_journal),
                "BELA_TEST_DURATIONS_DIR": str(self.directory / "durations"),
            }
            guards = [
                guard
                for guard in ("suite", "doctests")
                if f"tests/py/guards/test_sympy_{guard}.py" in files
            ]
            code = self.stage(
                name,
                [
                    *PYTEST,
                    "--slow",
                    "-n",
                    "auto",
                    "--dist",
                    "loadfile",
                    "--prestart-guards=" + (",".join(guards) or "none"),
                    *PLUGIN,
                    f"@{args}",
                ],
                env,
                reset=out,
            )
            shard = inventory(out)
            expected = set().union(*(module_nodes[file] for file in files))
            if shard is not None:
                self.finished.update(set(shard["finished"]) & expected)
                self.skipped.update(set(shard["skipped"]) & expected)
                self.failures.update(shard["failures"])
            finished, skipped = self.read_journal()
            self.finished.update(finished & expected)
            self.skipped.update(skipped & expected)
            self.active_journal = None
            if (
                not shard
                or not shard["complete"]
                or set(shard["collected"]) != expected
            ):
                inventories_complete = False
                self.stages[name]["inventory_mismatch"] = True
                code = code or 2
            result = 124 if code == 124 else result or code
            self.report()
        atomic_json(
            self.directory / "baseline.json",
            {
                "commit": data["commit"],
                "complete": inventories_complete and self.finished == self.expected,
                "collected": nodes,
                "failures": sorted(self.failures),
                "skipped": sorted(self.skipped),
                "exit": result,
            },
        )
        return result


def terminate(signum, frame):
    raise SystemExit(128 + signum)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tier", choices=("python",))
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--seconds", type=float, default=4 * 3600)
    parser.add_argument("--shards", type=int, default=4)
    parser.add_argument(
        "--reuse-extension",
        action="store_true",
        help="local measurement using an already built extension",
    )
    parser.add_argument("paths", nargs="*")
    args = parser.parse_intermixed_args()
    if not math.isfinite(args.seconds) or args.seconds <= 0 or args.shards <= 0:
        parser.error("seconds and shards must be positive")
    signal.signal(signal.SIGTERM, terminate)
    try:
        run = Nightly(args.output, args.seconds)
    except FileExistsError:
        parser.error(f"output directory already exists: {args.output}")
    try:
        run.python_scope = args.paths or ["tests/py"]
        run.stages["collection"] = {"state": "not-started"}
        if not args.reuse_extension and (
            code := run.stage("extension", ["just", "build-ext"])
        ):
            return code
        return run.python(args.paths, args.shards)
    finally:
        run.report()


if __name__ == "__main__":
    sys.exit(main())
