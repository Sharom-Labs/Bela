# /// script
# requires-python = ">=3.12"
# ///
"""Record pytest phase times and rank tests by median total time across runs."""

import argparse
import gzip
import json
import os
import time
from collections import defaultdict
from math import fsum
from pathlib import Path
from statistics import median
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target/test-durations"
LATEST = ROOT / "target/test-durations.json"
PHASES = ("setup", "call", "teardown")
THRESHOLDS = (1, 0.1, 0.01, 0.001)
THRESHOLD_LABELS = ("1 s", "100 ms", "10 ms", "1 ms")


def pytest_configure(config):
    # xdist forwards test reports to the controller. Recording on workers too
    # would count the same phase twice, and would need one writer per worker.
    if not hasattr(config, "workerinput") and not config.getoption("collectonly"):
        out = Path(os.environ.get("BELA_TEST_DURATIONS_DIR", OUT))
        latest = Path(os.environ.get("BELA_TEST_DURATIONS_JSON", LATEST))
        config.pluginmanager.register(
            DurationLog(out, latest), "bela-test-duration-log"
        )


class DurationLog:
    def __init__(self, out, latest):
        self.out = out
        self.latest = latest
        self.totals = defaultdict(float)

    def pytest_sessionstart(self, session):
        self.out.mkdir(parents=True, exist_ok=True)
        name = f"{time.time_ns()}-{uuid4().hex}.jsonl.gz"
        self.final = self.out / name
        self.partial = self.out / f"{name}.partial"
        self.writer = gzip.open(self.partial, "xt", compresslevel=1, encoding="utf-8")  # noqa: SIM115 - closes in sessionfinish
        self.write(
            {
                "version": 1,
                "slow": session.config.getoption("--slow", default=False),
                "reference_mode": session.config.getoption(
                    "--reference-mode", default="cached"
                ),
            }
        )

    def write(self, row):
        self.writer.write(json.dumps(row, separators=(",", ":")) + "\n")

    def pytest_runtest_logreport(self, report):
        # A synthetic xdist worker-crash report has no measured phase.
        self.totals[report.nodeid] += report.duration if report.when in PHASES else 0
        if report.when in PHASES:
            self.write(
                [report.nodeid, report.when, report.duration, "slow" in report.keywords]
            )

    def pytest_sessionfinish(self, session, exitstatus):
        self.writer.close()
        self.partial.replace(self.final)
        files = defaultdict(float)
        for nodeid, seconds in self.totals.items():
            files[nodeid.partition("::")[0]] += seconds
        self.latest.parent.mkdir(parents=True, exist_ok=True)
        # Each controller writes its own temporary file. The last completed
        # snapshot wins, without exposing partial JSON to concurrent readers.
        partial = self.latest.with_name(f"{self.latest.name}.{uuid4().hex}.partial")
        try:
            with partial.open("x", encoding="utf-8") as stream:
                json.dump(
                    {"tests": self.totals, "files": files},
                    stream,
                    separators=(",", ":"),
                )
                stream.write("\n")
            partial.replace(self.latest)
        finally:
            partial.unlink(missing_ok=True)

    def pytest_terminal_summary(self, terminalreporter):
        totals = self.totals.values()
        counts = ", ".join(
            f"{sum(seconds > threshold for seconds in totals):,} over {label}"
            for threshold, label in zip(THRESHOLDS, THRESHOLD_LABELS, strict=True)
        )
        terminalreporter.write_line(f"Test durations ({len(totals):,} tests): {counts}")


def summarize(paths, *, regular_only=True):
    """Sum a run's phases per case, then take medians across distinct runs."""
    runs = defaultdict(list)
    for path in paths:
        with gzip.open(path, "rt", encoding="utf-8") as stream:
            metadata = json.loads(next(stream))
            if metadata.get("version") != 1:
                raise ValueError(f"unsupported test duration log: {path}")
            if metadata.get("reference_mode", "cached") != "cached" or (
                regular_only and metadata["slow"]
            ):
                continue
            times = defaultdict(lambda: [0.0] * len(PHASES))
            for line in stream:
                name, phase, seconds, *slow = json.loads(line)
                if regular_only and slow and slow[0]:
                    continue
                times[name][PHASES.index(phase)] += seconds
            for name, values in times.items():
                runs[name].append((sum(values), values[1]))

    tests = []
    for name, samples in runs.items():
        totals, calls = zip(*samples, strict=True)
        tests.append((name, median(totals), median(calls), len(samples)))
    tests.sort(key=lambda row: (-row[1], row[0]))

    totals_by_file = defaultdict(float)
    for name, seconds, _, _ in tests:
        totals_by_file[name.partition("::")[0]] += seconds
    files = sorted(totals_by_file.items(), key=lambda row: (-row[1], row[0]))
    return tests, files


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", nargs="?", type=Path, default=OUT)
    parser.add_argument("--tests", type=int, default=100)
    parser.add_argument("--files", type=int, default=20)
    parser.add_argument("--include-slow-runs", action="store_true")
    args = parser.parse_args()
    tests, files = summarize(
        sorted(args.directory.glob("*.jsonl.gz")),
        regular_only=not args.include_slow_runs,
    )
    if not tests:
        parser.error(f"no timed tests in {args.directory}")
    print(f"{len(tests)} tests across {len(files)} files; median across recorded runs")
    print(f"Serial phase-time estimate: {fsum(row[1] for row in tests):.3f} s")
    for threshold in THRESHOLDS:
        count = sum(seconds > threshold for _, seconds, _, _ in tests)
        print(f"{count:7d} over {threshold:g} s")
    print("\nTOTAL(s)   CALL(s)   RUNS  TEST")
    for name, total, call, seen in tests[: args.tests]:
        print(f"{total:8.4f} {call:9.4f} {seen:6d}  {name}")
    print("\nSUM OF TEST MEDIANS(s)  FILE")
    for name, total in files[: args.files]:
        print(f"{total:22.4f}  {name}")


if __name__ == "__main__":
    main()
