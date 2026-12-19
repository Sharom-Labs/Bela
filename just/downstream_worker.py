"""Run one pytest collection or item; the parent owns deadlines and journals."""

import json
import os
import platform
from pathlib import Path
import sys

import pytest


class Record:
    def __init__(self, node):
        self.node = node
        self.items = []
        self.errors = []
        self.phases = []

    @pytest.hookimpl(tryfirst=True)
    def pytest_collection(self, session):
        if self.node is not None:
            session.config.args = [self.node]

    def pytest_collection_finish(self, session):
        self.items = [item.nodeid for item in session.items]

    def pytest_collectreport(self, report):
        if report.failed or report.skipped:
            self.errors.append({
                "node": report.nodeid, "status": report.outcome,
                "detail": report.longreprtext[-8192:],
            })

    def pytest_runtest_logreport(self, report):
        self.phases.append({
            "node": report.nodeid, "phase": report.when, "status": report.outcome,
            "xfail": getattr(report, "wasxfail", None),
            "detail": report.longreprtext[-8192:] if report.longrepr else None,
        })


def main():
    mode, version, destination, node, *options = sys.argv[1:]
    import sympy

    dialect = mode == "sympy_bela"
    if bool(getattr(sympy, "__bela__", False)) != dialect or (
        not dialect and sympy.__version__ != version
    ):
        raise RuntimeError(f"wrong backend for {mode}: {sympy!r} ({sympy.__version__})")
    # Match python -m pytest, with project-local imports ahead of site-packages.
    sys.path.insert(0, os.getcwd())
    plugin = Record(node or None)
    flags = ["--collect-only", "--continue-on-collection-errors"] if not node else []
    code = int(pytest.main([*options, *flags], plugins=[plugin]))
    Path(destination).write_text(json.dumps({
        "version": sympy.__version__, "python": platform.python_version(),
        "arch": platform.machine(), "exit": code, "items": plugin.items,
        "collection_errors": plugin.errors, "phases": plugin.phases,
    }), encoding="utf-8")
    return code


if __name__ == "__main__":
    sys.exit(main())
