# /// script
# requires-python = ">=3.12"
# ///
"""Collect failures in the pytest controller, including setup/teardown/collection."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


from just.checks import gate_record

failures = set()


def pytest_sessionstart(session):
    failures.clear()


def pytest_runtest_logreport(report):
    if report.failed and report.nodeid:
        failures.add(report.nodeid)


def pytest_collectreport(report):
    if report.failed and report.nodeid:
        failures.add(report.nodeid)


def pytest_sessionfinish(session, exitstatus):
    if not hasattr(session.config, "workerinput"):
        gate_record.publish("python", sorted(failures), int(exitstatus))
