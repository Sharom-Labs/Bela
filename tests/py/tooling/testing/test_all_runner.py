"""Complete gate overlap, budgeting and failure propagation stay explicit."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
import threading
from contextlib import nullcontext

import pytest


@pytest.fixture
def runner(monkeypatch, tmp_path):
    path = Path(__file__).resolve().parents[4] / "just/testing/test_all.py"
    spec = importlib.util.spec_from_file_location("complete_gate", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    monkeypatch.setattr(module, "ROOT", tmp_path)
    monkeypatch.setattr(
        module.gate_record,
        "snapshot",
        lambda root: {
            "schema": 1,
            "head": "fixture",
            "worktree_hash": "fixture",
            "failed_python": [],
            "failed_rust": [],
        },
    )
    module.allotments = []

    def allot(*args, **kwargs):
        module.allotments.append(kwargs)
        return nullcontext(8)

    monkeypatch.setattr(module.slots, "allot", allot)
    monkeypatch.setattr(module.slots, "unit", lambda: nullcontext())
    monkeypatch.setattr(module.slots, "build_lock", lambda *a: nullcontext())
    monkeypatch.setattr(
        module.slots,
        "environment",
        lambda count: {"BELA_SLOTS": str(count), "BELA_SLOTS_LOCAL": "parent-pool"},
    )
    return module


@pytest.mark.parametrize(
    "python,native,report", [(0, 0, 0), (1, 0, 0), (0, 101, 0), (0, 0, 2)]
)
def test_every_suite_runs_and_report_is_last(
    runner, monkeypatch, python, native, report
):
    started, release = threading.Event(), threading.Event()
    calls = []

    def native_run():
        started.set()
        assert release.wait(5)
        calls.append("native-done")
        return native

    def run(command, env=None):
        if command == ["just", "build-ext"]:
            calls.append("build")
            return 0
        if "--build-only" in command:
            # The Rust tests compile before the gate's allotment (they take
            # the build lock, never waited for while holding slots).
            assert "just/testing/test_rust.py" in command
            assert not started.is_set()
            calls.append("rust-build")
            return 0
        if "just/testing/test_python.py" in command:
            # It runs every test: the upstream guards start with it.
            assert "--prestart-guards" in command
            assert started.wait(5)
            calls.append("python")
            release.set()
            return python
        assert "just/testing/test_report.py" in command
        assert "native-done" in calls
        calls.append("report")
        return report

    monkeypatch.setattr(runner, "native_suites", native_run)
    monkeypatch.setattr(runner, "run", run)
    assert runner.main() == (python or native or report)
    assert calls[:2] == ["build", "rust-build"] and calls[-1] == "report"
    assert runner.allotments == [{"elastic": True}]


def test_native_child_pool_is_independent(runner, monkeypatch):
    calls = []
    local = []

    def run(command, env):
        assert env["BELA_SLOTS"] == "1"
        directory = Path(env["BELA_SLOTS_LOCAL"])
        assert directory.is_dir() and str(directory) != "parent-pool"
        local.append(directory)
        calls.append(command)
        return 101 if "just/testing/test_rust.py" in command else 0

    monkeypatch.setattr(runner, "run", run)
    assert runner.native_suites() == 101
    assert len(calls) == 1
    assert "--include-ignored" in calls[0]
    assert all(not directory.exists() for directory in local)


def test_failed_extension_build_stops_before_execution(runner, monkeypatch):
    calls = []
    monkeypatch.setattr(
        runner, "run", lambda command, env=None: calls.append(command) or 3
    )
    assert runner.main() == 3
    assert calls == [["just", "build-ext"]]


def test_failed_rust_prebuild_is_not_lost_if_execution_later_passes(
    runner, monkeypatch
):
    monkeypatch.setattr(runner, "native_suites", lambda **kwargs: 0)
    monkeypatch.setattr(
        runner, "run", lambda command, env=None: 101 if "--build-only" in command else 0
    )
    assert runner.main() == 101


def test_pilot_does_not_replace_ordinary_gate_record(runner, monkeypatch):
    import json

    normal = runner.gate_record.result_path(runner.ROOT)
    runner.gate_record.atomic_json(normal, {"certification": "preserved"})
    monkeypatch.setenv(runner.nightly_impact.FLAG, "1")
    monkeypatch.setenv("CI_JOB_ID", "123")
    output = runner.ROOT / "target/nightly-impact/123"
    calls = []
    session = object()

    def prepare(root, path):
        assert (root, path) == (runner.ROOT, output)
        calls.append("prepare outside test slots")
        assert not runner.allotments
        return nullcontext(session)

    def run(value):
        assert value is session
        calls.append("run pilot")
        return 0

    monkeypatch.setattr(runner.nightly_impact, "prepare", prepare)
    monkeypatch.setattr(runner, "run_gate", run)
    assert runner.main() == 0
    assert calls == ["prepare outside test slots", "run pilot"]
    assert json.loads(normal.read_text()) == {"certification": "preserved"}
    result = json.loads((output / "test-gate.json").read_text())
    assert result["nightly_impact_pilot"] and result["full_gate_required"]
