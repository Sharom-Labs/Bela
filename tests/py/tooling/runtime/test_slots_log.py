"""The slot limiter's wait-time log and `slots.py report`."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json
import os

import pytest
import slots

from just.runtime import _slots_build, _slots_log


@pytest.fixture
def log(tmp_path, monkeypatch):
    for key in list(os.environ):
        if key.startswith(("BELA_SLOTS", "BELA_BUILD_LOCK")):
            monkeypatch.delenv(key)
    monkeypatch.setattr(slots, "DIR", tmp_path / "slots")
    monkeypatch.setattr(slots, "TOTAL", 4)
    monkeypatch.setattr(slots, "_memory_low", lambda: False)
    monkeypatch.setattr(_slots_build, "DIR", tmp_path / "build")
    monkeypatch.setattr(_slots_build, "POLL", 0.02)
    path = tmp_path / "log.jsonl"
    monkeypatch.setenv("BELA_WAIT_LOG", str(path))
    return path


def lines(path):
    return [json.loads(x) for x in path.read_text().splitlines()]


def test_allotment_records_wait_hold_and_counts(log):
    with slots.allot(2, "demo"):
        pass
    (entry,) = lines(log)
    assert entry["kind"] == "slots"
    assert entry["label"] == "demo"
    assert entry["want"] == 2 and entry["got"] == 2
    assert entry["wait"] >= 0 and entry["hold"] >= 0


def test_build_lock_records_once_and_not_when_nested(log):
    # The nested holder is exempt: it holds nothing.
    with slots.build_lock("build demo"), slots.build_lock("nested"):
        pass
    (entry,) = lines(log)
    assert entry["kind"] == "build" and entry["label"] == "build demo"


def test_inherited_allotment_is_not_recorded(log):
    with slots.allot(1, "outer"), slots.allot(1, "inner"):
        pass
    assert [e["label"] for e in lines(log)] == ["outer"]


def test_cli_build_run_does_not_double_count_either_wait(log, monkeypatch):
    receipt = log.with_name("cli-grants.jsonl")
    monkeypatch.setenv("BELA_SLOTS_GRANT_FILE", str(receipt))
    monkeypatch.setattr(slots.subprocess, "run", lambda *a, **kw: object())
    slots.run(["cargo", "check"], want=2, build=True)
    assert [row.get("slots") for row in lines(receipt)] == [None, 2]


def test_empty_setting_turns_logging_off(log, monkeypatch):
    monkeypatch.setenv("BELA_WAIT_LOG", "")
    with slots.allot(1, "quiet"):
        pass
    assert not log.exists()


def test_report_sums_waits_per_worktree(log, capsys):
    for wait in (1.0, 3.0):
        _slots_log.record("build", "cargo", wait, 10.0)
    _slots_log.record("slots", "pytest", 0.5, 2.0)
    assert _slots_log.report(["1"]) == 0
    out = capsys.readouterr().out
    tree = _slots_log.worktree(os.getcwd())
    build = next(x for x in out.splitlines() if x.startswith(tree) and " build " in x)
    assert build.split()[2:5] == ["2", "4s", "2s"]  # count, waited, per call
