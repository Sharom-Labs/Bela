"""Opt-in worker timelines; not loaded on the ordinary test path.

Set BELA_TEST_TIMELINE_DIR when invoking the normal test runner. Times are
process-local monotonic values plus a session wall-clock anchor for alignment.
Protocol spans include CPU-slot waiting; pytest phase durations do not.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import json
import os
import time

import pytest


def pytest_configure(config):
    directory = os.environ.get("BELA_TEST_TIMELINE_DIR")
    if directory:
        config.pluginmanager.register(
            Timeline(config, Path(directory)), "worker-timeline"
        )


class Timeline:
    def __init__(self, config, directory):
        self.directory = directory
        self.worker = getattr(config, "workerinput", {}).get("workerid", "controller")
        self.started = time.monotonic()
        self.anchor = time.time()
        self.events = []
        self.slot_waits = []
        self.phases = {}
        self.collection = None
        self.finished_collection = None

    def pytest_sessionstart(self, session):
        self.collection = time.monotonic() - self.started

    def pytest_collection_finish(self, session):
        self.finished_collection = time.monotonic() - self.started

    @pytest.hookimpl(wrapper=True, tryfirst=True)
    def pytest_runtest_protocol(self, item, nextitem):
        start, cpu = time.monotonic(), time.process_time()
        try:
            return (yield)
        finally:
            self.events.append(
                [
                    item.nodeid,
                    start - self.started,
                    time.monotonic() - self.started,
                    time.process_time() - cpu,
                ]
            )

    def slot_wait(self, start, stop):
        self.slot_waits.append([start - self.started, stop - self.started])

    def pytest_runtest_logreport(self, report):
        file = report.nodeid.split("::", 1)[0]
        phases = self.phases.setdefault(file, {})
        phases[report.when] = phases.get(report.when, 0.0) + report.duration

    def pytest_sessionfinish(self, session, exitstatus):
        self.directory.mkdir(parents=True, exist_ok=True)
        data = {
            "worker": self.worker,
            "pid": os.getpid(),
            "anchor": self.anchor,
            "elapsed": time.monotonic() - self.started,
            "collection_started": self.collection,
            "collection_finished": self.finished_collection,
            "exitstatus": int(exitstatus),
            "protocols": self.events,
            "slot_waits": self.slot_waits,
            "phase_seconds_by_file": self.phases,
        }
        (self.directory / f"{self.worker}-{os.getpid()}.json").write_text(
            json.dumps(data),
            encoding="utf-8",
        )
