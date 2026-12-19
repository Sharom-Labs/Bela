"""Quiet per-test output with a wall-clock heartbeat (controller only)."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import math
import os
import threading
import time

import pytest

from just import slots


def pytest_addoption(parser):
    parser.addoption(
        "--progress-interval",
        type=float,
        default=10.0,
        help="Seconds between test progress updates (default: 10)",
    )


@pytest.hookimpl(optionalhook=True)
def pytest_xdist_make_scheduler(config, log):
    if config.getoption("dist", default=None) == "loadfile":
        from just.testing.pytest_scheduler import IndexedLoadFileScheduling

        return IndexedLoadFileScheduling(config, log)
    return None


def pytest_configure(config):
    interval = config.getoption("--progress-interval")
    if interval <= 0 or not math.isfinite(interval):
        raise pytest.UsageError("--progress-interval must be finite and positive")
    if not hasattr(config, "workerinput"):
        from just.testing.pytest_file_costs import FileCosts

        config.pluginmanager.register(FileCosts(config), "file-costs")
        config.pluginmanager.register(Progress(config, interval), "timed-progress")


@pytest.hookimpl(wrapper=True, tryfirst=True)
def pytest_report_teststatus(report, config):
    category, _letter, _word = yield
    # Preserve categories: pytest still records all outcomes and prints its
    # normal failure details, warnings, durations and final summary.
    return category, "", ""


def format_status(completed, total):
    width = len(str(total))
    percent = 100 * completed / total if total else 100.0
    return f"{completed:{width}d}/{total} tests complete ({percent:5.1f}%)"


GUARD_WAITS = {
    "tests/py/guards/test_sympy_suite.py": "SymPy suite guard run",
    "tests/py/guards/test_sympy_doctests.py": "SymPy doctest guard run",
}


class Progress:
    def __init__(self, config, interval):
        self.config = config
        self.interval = interval
        self.stop = threading.Event()
        self.lock = threading.Lock()
        self.thread = None
        self.stream = None
        self.total = None
        self.completed = 0
        self.failed = 0
        self.running = {}
        self.guard_waits = {}
        self.started = time.monotonic()
        self.last_completion = self.started

    def pytest_sessionstart(self, session):
        self.started = self.last_completion = time.monotonic()
        reporter = self.config.pluginmanager.getplugin("terminalreporter")
        if reporter is None:
            return
        # Keep a dedicated descriptor before per-test fd capture starts. Writing
        # through fd 1 during a serial test would hide heartbeats in its capture.
        try:
            self.stream = os.fdopen(
                os.dup(reporter._tw._file.fileno()), "w", encoding="utf-8"
            )
        except (AttributeError, OSError, ValueError):
            self.stream = None
        self.thread = threading.Thread(target=self.heartbeat, daemon=True)
        self.thread.start()

    def pytest_collection_finish(self, session):
        if not self.config.pluginmanager.hasplugin("dsession"):
            self.total = len(session.items)

    @pytest.hookimpl(optionalhook=True)
    def pytest_xdist_node_collection_finished(self, node, ids):
        self.total = len(ids)

    def pytest_runtest_logstart(self, nodeid, location):
        with self.lock:
            self.running[nodeid] = time.monotonic()
            path, _, _ = nodeid.partition("::")
            if guard := GUARD_WAITS.get(path):
                self.guard_waits[nodeid] = guard

    def pytest_runtest_logfinish(self, nodeid, location):
        with self.lock:
            self.running.pop(nodeid, None)
            self.guard_waits.pop(nodeid, None)

    def stalled_details(self, now):
        # Called under self.lock; only show extra lines when completions stall.
        if self.total is None or now - self.last_completion < 2 * self.interval:
            return []
        if self.running:
            return [
                (
                    f"  waiting for {guard} ({now - started:.0f}s)"
                    if (guard := self.guard_waits.get(nodeid))
                    else f"  running for {now - started:4.0f}s: {nodeid}"
                )
                for nodeid, started in sorted(
                    self.running.items(), key=lambda item: item[1]
                )
            ]
        if self.completed < self.total:
            return ["  No test-start reports; waiting for workers or test resources."]
        return []

    def pytest_runtest_logreport(self, report):
        with self.lock:
            # The setup report arrives after the shared fixture returns, in
            # serial and xdist alike. A later stall belongs to the test itself.
            self.guard_waits.pop(report.nodeid, None)
            if report.failed:
                self.failed += 1
            # xdist reports a test its worker died in (a crash, or a hard
            # timeout) once, with when="???", and never finishes it.
            if report.when not in ("setup", "call"):
                self.completed += 1
                self.last_completion = time.monotonic()
                if report.when != "teardown":
                    self.running.pop(report.nodeid, None)

    def write_status(self):
        reporter = self.config.pluginmanager.getplugin("terminalreporter")
        if reporter is None:
            return
        with self.lock:
            now = time.monotonic()
            if self.total is None:
                status = "collecting tests"
            else:
                status = format_status(self.completed, self.total)
            message = (
                f"Python tests: {status}; {self.failed} failed reports; "
                f"{now - self.started:.0f}s elapsed; "
                f"{now - self.last_completion:.0f}s since last completion"
            )
            if (
                self.config.pluginmanager.hasplugin("worker-timeline")
                and (capacity := slots.current_capacity()) is not None
            ):
                message += f"; pool capacity {capacity} CPU slot(s)"
            message = "\n".join([message, *self.stalled_details(now)])
        if self.stream is not None:
            print(message, file=self.stream, flush=True)
        else:
            reporter.write_line(message)
            reporter.flush()

    def heartbeat(self):
        while not self.stop.wait(self.interval):
            self.write_status()

    def shutdown(self, *, final_status=False):
        self.stop.set()
        if self.thread is not None:
            self.thread.join()
        if final_status and self.total is not None:
            self.write_status()
        if self.stream is not None:
            self.stream.close()
            self.stream = None

    def pytest_sessionfinish(self, session, exitstatus):
        # The last completion can arrive between heartbeats, especially after
        # replacing crashed workers. Report the final count after joining.
        self.shutdown(final_status=True)

    def pytest_unconfigure(self, config):
        self.shutdown()
