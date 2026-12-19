"""Diagnostic timings remain opt-in and distinguish protocols from phases."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
import json
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parents[4]
spec = importlib.util.spec_from_file_location(
    "worker_timeline", ROOT / "just/testing/pytest_timeline.py"
)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


def test_timeline_accounting_and_worker_identity(tmp_path):
    config = SimpleNamespace(workerinput={"workerid": "gw2"})
    timeline = module.Timeline(config, tmp_path)
    timeline.pytest_sessionstart(None)
    timeline.pytest_collection_finish(None)
    timeline.slot_wait(timeline.started + 0.125, timeline.started + 0.25)
    protocol = timeline.pytest_runtest_protocol(
        SimpleNamespace(nodeid="a.py::test_a"), None
    )
    next(protocol)
    try:
        protocol.send(None)
    except StopIteration:
        pass
    for when, duration in [
        ("setup", 0.2),
        ("call", 0.3),
        ("call", 0.4),
        ("teardown", 0.1),
    ]:
        timeline.pytest_runtest_logreport(
            SimpleNamespace(nodeid="a.py::test_a", when=when, duration=duration)
        )
    timeline.pytest_sessionfinish(None, 1)
    data = json.loads(next(tmp_path.glob("gw2-*.json")).read_text())
    assert data["exitstatus"] == 1
    assert data["slot_waits"] == [[0.125, 0.25]]
    assert data["collection_finished"] >= data["collection_started"] >= 0
    assert data["phase_seconds_by_file"] == {
        "a.py": {"setup": 0.2, "call": 0.7, "teardown": 0.1}
    }
    assert len(data["protocols"]) == 1
    nodeid, start, stop, cpu = data["protocols"][0]
    assert nodeid == "a.py::test_a" and stop >= start >= 0 and cpu >= 0


def test_timeline_plugin_is_not_registered_without_opt_in(monkeypatch):
    monkeypatch.delenv("BELA_TEST_TIMELINE_DIR", raising=False)
    config = SimpleNamespace(
        pluginmanager=SimpleNamespace(
            register=lambda *a: (_ for _ in ()).throw(AssertionError())
        )
    )
    module.pytest_configure(config)
