"""Timeout delivery at cancellation is a timeout, never an unexplained exit."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest

from just.fuzzing import _fuzz_ops
from just.fuzzing import _fuzz_run as run


@pytest.mark.parametrize("timer", [False, True])
@pytest.mark.parametrize("elapsed", [0.1, 1.1])
def test_elapsed_deadline_without_signal_delivery(monkeypatch, timer, elapsed):
    ticks = iter([0.0, elapsed])
    monkeypatch.setattr(run.time, "perf_counter", lambda: next(ticks))
    monkeypatch.setattr(run.signal, "ITIMER_REAL", 0, raising=False)
    monkeypatch.setattr(run.signal, "setitimer", lambda *a: None, raising=False)
    monkeypatch.setattr(_fuzz_ops, "outcome", lambda *a: ["ok", "answer"])
    out, seconds, expired = run._timed_outcome({}, None, 1.0, timer)
    assert (out, seconds, expired) == (
        ["timeout"] if elapsed >= 1 else ["ok", "answer"],
        elapsed,
        elapsed >= 1,
    )
    assert not run._timer_running


@pytest.mark.parametrize(
    "phase", ["arming", "computation", "cancellation", "direct_exception"]
)
def test_alarm_at_each_timer_boundary(monkeypatch, phase):
    ticks = iter([0.0, 1.1])
    monkeypatch.setattr(run.time, "perf_counter", lambda: next(ticks))
    monkeypatch.setattr(run.signal, "ITIMER_REAL", 0, raising=False)

    def set_timer(kind, delay):
        if (delay and phase == "arming") or (not delay and phase == "cancellation"):
            run._alarm(0, None)

    def outcome(*args):
        if phase == "direct_exception":
            raise run.FuzzTimeout
        if phase == "computation":
            run._alarm(0, None)
        return ["ok", "answer"]

    monkeypatch.setattr(run.signal, "setitimer", set_timer, raising=False)
    monkeypatch.setattr(_fuzz_ops, "outcome", outcome)
    assert run._timed_outcome({}, None, 1.0, True) == (["timeout"], 1.1, True)
    # A still-pending alarm must not kill response serialization/the worker.
    run._alarm(0, None)
    assert not run._timer_running


def test_worker_restarts_after_timeout():
    case = {"kind": "expr", "desc": ["int", 1], "op": "srepr", "arg": None}
    driver = run.Driver(timeout=0.000001)
    try:
        assert driver.run(0, case, sides=("sympy_bela",))["sympy_bela"] == ["timeout"]
        assert driver.proc is None
        driver.timeout = 2.0
        assert driver.run(1, case, sides=("sympy_bela",))["sympy_bela"][0] == "ok"
        assert driver.started == 2
    finally:
        driver.close()
