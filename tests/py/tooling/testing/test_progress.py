"""Heartbeat output preserves pytest outcomes in serial and xdist runs."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import os
import runpy
import subprocess

import pytest


def test_fixed_width_counts_and_percentage():
    plugin = Path(__file__).resolve().parents[4] / "just/testing/pytest_progress.py"
    format_status = runpy.run_path(str(plugin))["format_status"]
    statuses = [format_status(n, 55021) for n in (0, 3502, 28024, 55021)]
    assert statuses == [
        "    0/55021 tests complete (  0.0%)",
        " 3502/55021 tests complete (  6.4%)",
        "28024/55021 tests complete ( 50.9%)",
        "55021/55021 tests complete (100.0%)",
    ]
    assert len({s.index("/") for s in statuses}) == 1
    assert len({len(s) for s in statuses}) == 1
    assert format_status(0, 0) == "0/0 tests complete (100.0%)"


def test_stall_details_track_running_tests():
    plugin = Path(__file__).resolve().parents[4] / "just/testing/pytest_progress.py"
    progress = runpy.run_path(str(plugin))["Progress"](None, 10)
    progress.total = 3
    progress.last_completion = 100
    progress.running = {"test_b.py::test_second": 105, "test_a.py::test_first": 90}
    assert progress.stalled_details(119) == []
    assert progress.stalled_details(120) == [
        "  running for   30s: test_a.py::test_first",
        "  running for   15s: test_b.py::test_second",
    ]
    progress.pytest_runtest_logfinish("test_a.py::test_first", None)
    assert len(progress.stalled_details(120)) == 1
    progress.pytest_runtest_logfinish("test_b.py::test_second", None)
    assert "waiting for workers" in progress.stalled_details(120)[0]
    progress.completed = 3
    assert progress.stalled_details(120) == []
    progress.total = None
    assert progress.stalled_details(120) == []


@pytest.mark.parametrize("workers", [[], ["-n", "2"]])
def test_heartbeat_and_outcomes(tmp_path, workers):
    (tmp_path / "test_probe.py").write_text(
        "import time\nimport pytest\n"
        "def test_pass(): time.sleep(0.25)\n"
        "def test_fail(): assert False, 'visible failure'\n"
        "@pytest.mark.skip(reason='visible skip')\n"
        "def test_skip(): pass\n"
        "@pytest.mark.xfail(reason='expected failure')\n"
        "def test_xfail(): assert False\n"
    )
    plugin_dir = Path(__file__).resolve().parents[4]
    env = dict(os.environ, PYTHONPATH=str(plugin_dir))
    env.pop("PYTEST_ADDOPTS", None)
    result = subprocess.run(
        [
            sys.executable,
            "-m",
            "pytest",
            "-p",
            "just.testing.pytest_progress",
            "--progress-interval=0.05",
            "-o",
            "addopts=",
            *workers,
            str(tmp_path),
        ],
        cwd=tmp_path,
        env=env,
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    assert result.returncode == 1, result.stdout + result.stderr
    assert "Python tests:" in result.stdout
    assert "since last completion" in result.stdout
    assert "4 tests complete" in result.stdout
    assert "visible failure" in result.stdout
    assert "1 failed, 1 passed, 1 skipped, 1 xfailed" in result.stdout
    assert "[100%]" not in result.stdout
    assert "pytest_progress" not in result.stderr


def test_shutdown_interrupts_a_long_heartbeat_wait(monkeypatch):
    import threading

    plugin = Path(__file__).resolve().parents[4] / "just/testing/pytest_progress.py"
    progress = runpy.run_path(str(plugin))["Progress"](None, 3600)
    waiting = threading.Event()
    stopped = threading.Event()
    original_wait = progress.stop.wait

    def wait(interval):
        waiting.set()
        return original_wait(interval)

    monkeypatch.setattr(progress.stop, "wait", wait)
    progress.thread = threading.Thread(target=progress.heartbeat, daemon=True)
    progress.thread.start()
    assert waiting.wait(5)

    def shutdown():
        progress.shutdown()
        stopped.set()

    threading.Thread(target=shutdown, daemon=True).start()
    assert stopped.wait(5), "shutdown waited for the heartbeat interval"
    assert not progress.thread.is_alive()


def test_heartbeat_labels_only_the_guard_setup_as_waiting():
    from types import SimpleNamespace

    from just.testing.pytest_progress import GUARD_WAITS, Progress

    progress = Progress(None, 10)
    progress.total = len(GUARD_WAITS)
    for path, label in GUARD_WAITS.items():
        node = f"{path}::test_still_passes[example]"
        progress.pytest_runtest_logstart(node, None)
        now = progress.running[node] + 30
        assert progress.stalled_details(now) == [f"  waiting for {label} (30s)"]
        progress.pytest_runtest_logreport(
            SimpleNamespace(nodeid=node, when="setup", failed=False)
        )
        assert progress.stalled_details(now) == [f"  running for   30s: {node}"]
        progress.pytest_runtest_logfinish(node, None)
