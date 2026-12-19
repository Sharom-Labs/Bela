# /// script
# requires-python = ">=3.12"
# ///
"""Run cargo test once and summarize stable libtest's harness/batch timings.

Stable Rust doesn't expose per-test timing events. We report the elapsed
totals it actually provides, without serializing tests, rerunning them, or
requiring nightly. A single-test vector harness may contain thousands of cases.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os
import re
import shlex
import subprocess
from time import monotonic as perf_counter

import slots

from just.checks import gate_record
from just.reference.doctest_cache import DoctestCache
from just.runtime._rust_test_owners import configure

ROOT = Path(__file__).resolve().parents[2]
ANSI = re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]")
HEADER = re.compile(r"^\s*Running (.+) \((.+)\)$")
RESULT = re.compile(
    r"^test result: .*? (\d+) passed; (\d+) failed; (\d+) ignored;.* finished in ([\d.]+)s"
)
TEST = re.compile(r"^test (.+?) \.\.\. (?:ok|FAILED|ignored)(?: .*)?$")


class Timings:
    def __init__(self):
        self.current = None
        self.rows = []
        self.harness_seconds = 0.0
        self.doctest_seconds = 0.0
        self.doctest_started = None
        self.empty_doctests = []
        self.failed_tests = []
        self.retry_targets = []

    def feed(self, line):
        line = ANSI.sub("", line).rstrip()
        if "to rerun pass " in line:
            hint = line.split("to rerun pass ", 1)[1].strip().strip("`")
            self.retry_targets.append(
                {
                    "cargo_args": shlex.split(hint),
                    "tests": list(self.failed_tests),
                }
            )
            self.failed_tests.clear()
        if match := re.match(r"^test (.+?) \.\.\. FAILED", line):
            self.failed_tests.append(match[1])
        header = HEADER.match(line)
        if header:
            self.current = {
                "harness": header[1],
                "binary": header[2],
                "test_names": [],
            }
        elif line.strip().startswith("Doc-tests "):
            if self.doctest_started is None:
                self.doctest_started = perf_counter()
            self.current = {
                "harness": line.strip(),
                "binary": None,
                "test_names": [],
            }
        elif self.current is not None:
            test = TEST.match(line)
            if test:
                self.current["test_names"].append(test[1])
            result = RESULT.match(line)
            if result:
                passed, failed, ignored = map(int, result.group(1, 2, 3))
                self.current.update(
                    seconds=float(result[4]),
                    passed=passed,
                    failed=failed,
                    ignored=ignored,
                )
                self.harness_seconds += self.current["seconds"]
                if self.current["binary"] is None:
                    self.doctest_seconds += self.current["seconds"]
                    if passed + failed + ignored == 0:
                        self.empty_doctests.append(
                            self.current["harness"].removeprefix("Doc-tests ")
                        )
                if passed + failed:
                    self.rows.append(self.current)
                self.current = None

    def report(self, top):
        rows = sorted(self.rows, key=lambda row: row["seconds"], reverse=True)[:top]
        print(f"\nSlowest {len(rows)} Rust test harnesses / batches (up to {top}):")
        print(
            "Stable Rust reports harness totals, not individual-test timings; no tests rerun."
        )
        print(f"{'time':>9} {'tests':>6}  harness / single-test batch")
        for row in rows:
            count = row["passed"] + row["failed"]
            binary = Path(row["binary"]).name if row["binary"] else "doctests"
            name = row["harness"]
            if count == 1 and len(row["test_names"]) == 1:
                name = row["test_names"][0]
            print(f"{row['seconds']:8.2f}s {count:6}  {name} [{binary}]")
        if not rows:
            print("No completed test-harness timings were reported.")
        print(
            "A single Rust test can be a vector batch containing thousands of numerical cases."
        )


def accounting(timings, start, end, slot_wait, doctest_end=None):
    elapsed = end - start
    doctest_overhead = (
        max(
            0.0,
            (doctest_end if doctest_end is not None else end)
            - timings.doctest_started
            - timings.doctest_seconds,
        )
        if timings.doctest_started is not None
        else 0.0
    )
    return {
        "elapsed_seconds": elapsed,
        "reported_harness_seconds": timings.harness_seconds,
        "slot_wait_seconds": slot_wait,
        "doctest_overhead_seconds": doctest_overhead,
        "other_seconds": elapsed
        - timings.harness_seconds
        - slot_wait
        - doctest_overhead,
    }


def report_accounting(totals):
    print("\nRust command wall-time breakdown (all harnesses, not just top 30):")
    print(
        f"{totals['elapsed_seconds']:9.2f}s  total elapsed (runner, including cache checks)"
    )
    print(f"{totals['reported_harness_seconds']:9.2f}s    reported harness wall time")
    print(f"{totals['slot_wait_seconds']:9.2f}s    waiting for CPU slots")
    print(
        f"{totals['doctest_overhead_seconds']:9.2f}s    doctest stage overhead (outside reported execution)"
    )
    print(
        f"{totals['other_seconds']:9.2f}s    Cargo/build/cache/startup/other (unclassified remainder)"
    )
    print(
        "Harness times are rounded by Rust; stage timing is observed from Cargo output."
    )


def rust_environment(root):
    """Use the project environment, not uv's fresh per-script temporary venv."""
    env = dict(os.environ)
    active = env.pop("VIRTUAL_ENV", None)
    project = root / ".venv"
    scripts = "Scripts" if os.name == "nt" else "bin"
    removed = {os.path.normcase(str(project / scripts))}
    if active:
        removed.add(os.path.normcase(str(Path(active) / scripts)))
    paths = [
        p
        for p in env.get("PATH", "").split(os.pathsep)
        if os.path.normcase(p) not in removed
    ]
    if project.is_dir():
        env["VIRTUAL_ENV"] = str(project)
        paths.insert(0, str(project / scripts))
    env["PATH"] = os.pathsep.join(paths)
    return env


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--top", type=int, default=30)
    parser.add_argument(
        "--skip-doctests",
        action="store_true",
        help="skip doctests and cache scanning; still build examples",
    )
    parser.add_argument(
        "--include-ignored",
        action="store_true",
        help="run slow/ignored Rust tests along with ordinary tests (with --skip-doctests)",
    )
    parser.add_argument(
        "--refresh-doctests",
        action="store_true",
        help="bypass and refresh the empty-doctest cache",
    )
    parser.add_argument(
        "--polys-vector-timings",
        action="store_true",
        help="enable per-case timings in the polys vector harness",
    )
    parser.add_argument(
        "--mp-vector-timings",
        action="store_true",
        help="enable per-case timings in the Bessel and special vector harnesses",
    )
    parser.add_argument(
        "--build-only",
        action="store_true",
        help="with --skip-doctests: compile what the run would, then stop",
    )
    parser.add_argument("cargo_args", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if args.top < 1:
        parser.error("--top must be positive")
    cargo_args = (
        args.cargo_args[1:] if args.cargo_args[:1] == ["--"] else args.cargo_args
    )
    if args.skip_doctests and (args.refresh_doctests or cargo_args):
        parser.error(
            "--skip-doctests cannot be combined with --refresh-doctests or Cargo arguments"
        )
    if args.include_ignored and (not args.skip_doctests or args.build_only):
        parser.error("--include-ignored requires --skip-doctests and a test run")
    if args.build_only and not args.skip_doctests:
        parser.error("--build-only requires --skip-doctests")
    if args.build_only:
        # The same commands and environment as the run, so it reuses them.
        for command in (
            ["cargo", "test", "--tests", "--no-run"],
            ["cargo", "build", "--profile", "test", "--examples"],
        ):
            with slots.build_allot(None, " ".join(command)) as (jobs, _):
                env = slots.environment(jobs, rust_environment(ROOT))
                code = subprocess.run(command, cwd=ROOT, env=env, check=False)
            if code.returncode:
                sys.exit(code.returncode)
        return
    timings = Timings()
    env = rust_environment(ROOT)
    if args.polys_vector_timings:
        env["BELA_POLYS_VECTOR_TIMINGS"] = "1"
    if args.mp_vector_timings:
        env["BELA_MP_VECTOR_TIMINGS"] = "1"
    start = perf_counter()
    if not cargo_args and not args.skip_doctests:
        print("Doctests: checking empty-scan cache (bounded preparation).", flush=True)
    cache = (
        DoctestCache(ROOT, env) if not cargo_args and not args.skip_doctests else None
    )
    if cache and args.refresh_doctests:
        cache.invalidate()
    cached = bool(cache and cache.hit() and not args.refresh_doctests)
    if args.skip_doctests:
        print(
            "Doctests: disabled; ordinary tests and example builds still run.",
            flush=True,
        )
        tests = ["cargo", "test", "--tests"]
        if args.include_ignored:
            tests.extend(["--", "--include-ignored"])
        commands = [tests, ["cargo", "build", "--profile", "test", "--examples"]]
    elif cached:
        print(
            "Doctests: cached empty scan; ordinary tests and example builds still run.",
            flush=True,
        )
        commands = [["cargo", "test", "--tests"]]
        if cache.examples:
            commands.append(["cargo", "build", "--profile", "test", "--examples"])
    else:
        if cache:
            reason = (
                "explicit refresh requested"
                if args.refresh_doctests
                else getattr(cache, "miss_reason", "cache miss")
            )
            print(f"Doctest cache miss: {reason}", flush=True)
        print(
            "Doctests: live (cache miss/refresh or explicit Cargo arguments).",
            flush=True,
        )
        commands = [["cargo", "test", *cargo_args]]
    executed = []
    slot_wait = 0.0
    # Cargo commands that compile and test are indivisible; yield between them.
    for cargo_command in commands:
        waiting = perf_counter()
        with slots.build_allot(None, " ".join(cargo_command)) as (jobs, _):
            slot_wait += perf_counter() - waiting
            cargo_env = slots.environment(jobs, env)
            cargo_command, child_env = configure(cargo_command, cargo_env, ROOT)
            executed.append(cargo_command)
            with subprocess.Popen(
                cargo_command,
                cwd=ROOT,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                env=child_env,
                text=True,
                encoding="utf-8",
                errors="replace",
            ) as child:
                for line in child.stdout:
                    print(line, end="", flush=True)
                    timings.feed(line)
                returncode = child.wait()
        if returncode:
            break
        if (
            cached
            and cargo_command == commands[-1]
            and cache.fingerprint() != cache.key
        ):
            print(
                "Doctest inputs changed during tests; checking doctests live.",
                flush=True,
            )
            cache.invalidate()
            commands.append(["cargo", "test", "--doc"])
            cached = False
    cargo_end = perf_counter()
    if cache and not returncode and not cached and cache.store(timings.empty_doctests):
        print("Doctests: saved successful empty scan.", flush=True)
    end = perf_counter() if cache else cargo_end
    totals = accounting(timings, start, end, slot_wait, cargo_end)
    timings.report(args.top)
    report_accounting(totals)
    output = ROOT / "target" / "rust-test-times.json"
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(
        json.dumps(
            {
                "command": ["cargo", "test", *cargo_args],
                "returncode": returncode,
                "commands": executed,
                "doctest_cache_hit": cached,
                "doctests_skipped": args.skip_doctests,
                "granularity": "harness",
                "wall_time": totals,
                "timings": timings.rows,
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    # Cargo's rerun hints describe targets, not libtest selection flags.
    # A nightly retry must not silently drop a failing ignored test.
    if args.include_ignored or "--include-ignored" in cargo_args:
        for target in timings.retry_targets:
            target["cargo_args"].extend(["--", "--include-ignored"])
    gate_record.publish("rust", timings.retry_targets, returncode)
    sys.exit(returncode)


if __name__ == "__main__":
    main()
