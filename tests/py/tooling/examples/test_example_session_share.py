"""Example results shared by a session's workers are computed once per
session (never across sessions), and bela still runs in every session."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import example_compare


def test_a_session_computes_each_shared_result_once(tmp_path, monkeypatch):
    monkeypatch.setattr(example_compare, "SESSION", tmp_path / "run-a" / "shared")
    calls = []

    def compute():
        calls.append(1)
        return {"cells": [1, "two", None]}

    first = example_compare.session_shared("record x", compute)
    again = example_compare.session_shared("record x", compute)
    assert first == again == {"cells": [1, "two", None]} and len(calls) == 1
    example_compare.session_shared("record y", compute)
    assert len(calls) == 2
    # Another session recomputes it.
    monkeypatch.setattr(example_compare, "SESSION", tmp_path / "run-b" / "shared")
    example_compare.session_shared("record x", compute)
    assert len(calls) == 3


def test_without_a_session_nothing_is_shared(monkeypatch):
    monkeypatch.setattr(example_compare, "SESSION", None)
    calls = []
    for _ in range(2):
        example_compare.session_shared("record", lambda: calls.append(1) or 7)
    assert len(calls) == 2


def test_concurrent_workers_compute_it_once(tmp_path, monkeypatch):
    # Separate open files lock each other out (flock/msvcrt), as the
    # workers' processes do.
    import threading
    import time
    from concurrent.futures import ThreadPoolExecutor

    monkeypatch.setattr(example_compare, "SESSION", tmp_path / "shared")
    calls, lock = [], threading.Lock()

    def compute():
        with lock:
            calls.append(1)
        time.sleep(0.2)
        return [1, 2]

    with ThreadPoolExecutor(4) as pool:
        values = list(
            pool.map(lambda _: example_compare.session_shared("x", compute), range(4))
        )
    assert values == [[1, 2]] * 4 and len(calls) == 1
