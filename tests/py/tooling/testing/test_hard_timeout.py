"""Per-test hard timeouts (just/testing/pytest_hard_timeout.py): a test over
its limit fails, whatever it is stuck in, and the run still finishes."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json
import os
import subprocess
import time

import pytest

from just.testing import pytest_hard_timeout as hard

ROOT = Path(__file__).resolve().parents[4]
LIMIT = 0.5
GRACE = 1.0  # Preserve time for the serial soft-stop report under load.
# This case expects neither stage to fire. Bypass the longer recovery grace
# used by the other cases while still outwaiting a prematurely armed timer.
OUTSIDE_TEST_GRACE = 0.125
OUTSIDE_TEST_WAIT = LIMIT + OUTSIDE_TEST_GRACE + 0.125
OVERRIDE_WAIT = 0.75  # Longer than the default limit, shorter than hard expiry.

HANGING = f"""
import time, pytest
from threading import Event

def test_spins():
    while True:
        pass

def test_blocks():
    Event().wait()  # The soft exception cannot wake this blocked thread.

def test_after_the_hang():
    pass

@pytest.mark.timeout(30)
def test_marked_slow():
    time.sleep({OVERRIDE_WAIT})
"""

SWALLOWING = """
def test_first():
    pass

def test_swallows_the_soft_stop():
    while True:
        try:
            while True:
                pass
        except BaseException:
            pass

def test_last():
    pass
"""


def outcomes(tmp_path):
    """{test name: passed/failed/error} from the run's JUnit report (the
    progress plugin hides pytest's status words)."""
    import xml.etree.ElementTree as ET

    found = {}
    for case in ET.parse(tmp_path / "report.xml").iter("testcase"):
        kinds = [child.tag for child in case if child.tag in ("failure", "error")]
        name = f"{case.get('classname').split('.')[-1]}.py::{case.get('name')}"
        # One test can have a call failure and a teardown error: keep both.
        for kind in kinds or ["passed"]:
            found.setdefault(name, set()).add({"failure": "failed"}.get(kind, kind))
    return found


def run_pytest(tmp_path, *args, timeout=120, grace=GRACE):
    # These synthetic child sessions exercise only xdist and the timeout and
    # progress plugins. Avoid importing unrelated integrations in each worker.
    env = dict(os.environ, PYTHONPATH=str(ROOT), PYTEST_DISABLE_PLUGIN_AUTOLOAD="1")
    env.pop("PYTEST_ADDOPTS", None)
    env.pop("BELA_TEST_TIMEOUT", None)
    started = time.monotonic()
    result = subprocess.run(
        [
            sys.executable,
            "-m",
            "pytest",
            "-p",
            "xdist.plugin",
            "-p",
            "just.testing.pytest_progress",
            "-p",
            "just.testing.pytest_hard_timeout",
            "--progress-interval=0.5",
            "-o",
            "addopts=",
            "-rA",
            f"--junitxml={tmp_path / 'report.xml'}",
            f"--test-timeout={LIMIT}",
            f"--test-timeout-grace={grace}",
            *args,
            str(tmp_path),
        ],
        cwd=tmp_path,
        env=env,
        capture_output=True,
        text=True,
        timeout=timeout,
        check=False,
    )
    return result, time.monotonic() - started


@pytest.mark.parametrize("workers", [[], ["-n", "1", "--dist", "loadfile"]])
@pytest.mark.slow
def test_slow_collection_and_waiting_to_start_do_not_spend_test_budget(
    tmp_path, workers
):
    (tmp_path / "conftest.py").write_text(
        "import time, pytest\n"
        f"def pytest_sessionstart(session): time.sleep({OUTSIDE_TEST_WAIT})\n"
        "@pytest.hookimpl(hookwrapper=True)\n"
        "def pytest_runtest_protocol(item, nextitem):\n"
        f"    time.sleep({OUTSIDE_TEST_WAIT})  # like waiting for a CPU slot\n"
        "    yield\n",
        encoding="utf-8",
    )
    (tmp_path / "test_slow_collect.py").write_text(
        "import time\n"
        f"time.sleep({OUTSIDE_TEST_WAIT})  # during collection\n"
        "def test_fast(): pass\n",
        encoding="utf-8",
    )
    result, _ = run_pytest(
        tmp_path, *workers, "--max-worker-restart=0", grace=OUTSIDE_TEST_GRACE
    )
    assert result.returncode == 0, result.stdout + result.stderr
    assert outcomes(tmp_path) == {"test_slow_collect.py::test_fast": {"passed"}}
    assert "replacing crashed worker" not in result.stdout


@pytest.mark.slow
def test_crashed_worker_does_not_strand_single_test_files(tmp_path):
    (tmp_path / "test_a_crash.py").write_text(
        "import os\ndef test_dies(): os._exit(73)\n", encoding="utf-8"
    )
    for name in ("b_prefetched", "c_queued", "d_queued"):
        (tmp_path / f"test_{name}.py").write_text(
            "def test_survives(): pass\n", encoding="utf-8"
        )
    result, _ = run_pytest(tmp_path, "-n", "1", "--dist", "loadfile", timeout=30)
    output = result.stdout + result.stderr
    assert result.returncode == 1, output
    assert "test_a_crash.py::test_dies" in output
    assert outcomes(tmp_path) == {
        "test_a_crash.py::test_dies": {"error"},
        "test_b_prefetched.py::test_survives": {"passed"},
        "test_c_queued.py::test_survives": {"passed"},
        "test_d_queued.py::test_survives": {"passed"},
    }


def test_xdist_run_fails_hung_tests_replaces_the_worker_and_finishes(tmp_path):
    (tmp_path / "test_hanging.py").write_text(HANGING)
    (tmp_path / "test_swallowing.py").write_text(SWALLOWING)
    result, seconds = run_pytest(tmp_path, "-n", "2", "--dist", "loadfile")
    out = result.stdout + result.stderr
    assert result.returncode == 1, out
    assert outcomes(tmp_path) == {
        # Python code stops at the limit (soft stage), its worker goes on.
        "test_hanging.py::test_spins": {"failed"},
        # A blocking call, and code swallowing the soft stop, end their
        # worker; the rest of each file runs on a replacement, the killed
        # test is not run again. (pytest counts them failed; JUnit calls a
        # report outside setup/call/teardown an error.)
        "test_hanging.py::test_blocks": {"error"},
        "test_hanging.py::test_after_the_hang": {"passed"},
        "test_hanging.py::test_marked_slow": {"passed"},
        "test_swallowing.py::test_first": {"passed"},
        "test_swallowing.py::test_swallows_the_soft_stop": {"error"},
        "test_swallowing.py::test_last": {"passed"},
    }, out
    assert (
        f"TestTimeout: Timeout: test_hanging.py::test_spins exceeded its {LIMIT:g} s"
        in out
    )
    assert "Timeout: every thread's stack at the limit" in out
    assert (
        f"Hard timeout: test_hanging.py::test_blocks exceeded its {LIMIT:g} s limit"
        in out
    )
    assert "in test_blocks" in out  # the dumped stack names the test
    assert "Hard timeout: test_swallowing.py::test_swallows_the_soft_stop" in out
    assert "replacing crashed worker" in out
    assert "3 failed, 4 passed" in out, out
    assert "7/7 tests complete" in out, out
    assert seconds < 90, seconds


def test_serial_run_fails_a_spinning_test_and_continues(tmp_path):
    (tmp_path / "test_serial.py").write_text(
        "import time, pytest\n"
        "def test_spins():\n    while True:\n        pass\n"
        "@pytest.fixture\ndef slow_fixture():\n    while True:\n        pass\n"
        "def test_setup_spins(slow_fixture):\n    pass\n"
        "@pytest.fixture\ndef slow_cleanup():\n    yield\n    while True:\n        pass\n"
        "def test_teardown_spins(slow_cleanup):\n    pass\n"
        "def test_after():\n    pass\n"
    )
    result, _ = run_pytest(tmp_path)
    out = result.stdout + result.stderr
    assert result.returncode == 1, out
    assert (tmp_path / "report.xml").is_file(), out
    assert outcomes(tmp_path) == {
        "test_serial.py::test_spins": {"failed"},
        "test_serial.py::test_setup_spins": {"error"},
        "test_serial.py::test_teardown_spins": {"error"},
        "test_serial.py::test_after": {"passed"},
    }, out


def test_zero_disables_and_markers_must_be_positive(tmp_path):
    (tmp_path / "test_marks.py").write_text(
        "import time, pytest\n"
        f"def test_longer_than_default():\n    time.sleep({OVERRIDE_WAIT})\n"
        "@pytest.mark.timeout(0)\ndef test_bad_marker():\n    pass\n"
    )
    result, _ = run_pytest(tmp_path, "--test-timeout=0", "-k", "longer")
    assert result.returncode == 0, result.stdout + result.stderr
    result, _ = run_pytest(tmp_path, "-k", "bad_marker")
    assert result.returncode != 0
    assert "needs a positive number of seconds" in result.stdout + result.stderr


def test_backstop_kills_a_worker_past_its_record_deadline(tmp_path):
    victim = subprocess.Popen(
        [sys.executable, "-c", "from threading import Event; Event().wait()"]
    )
    try:
        controller = hard.Controller()
        controller.directory = str(tmp_path)
        record = {"pid": victim.pid, "nodeid": "t.py::test_x", "limit": 1, "grace": 1}
        path = tmp_path / "gw0"
        path.write_text(json.dumps({**record, "kill_at": time.time() + 60}) + "\n")
        controller.backstop(time.time())
        assert victim.poll() is None  # not yet due
        path.write_text(json.dumps({**record, "kill_at": time.time() - 1}) + "\n")
        controller.backstop(time.time())
        assert victim.wait(10) != 0
        # The crash report then names the hard timeout.
        report = type("Report", (), {"longrepr": "crashed"})()
        report.node = type("Node", (), {"workerinput": {"workerid": "gw0"}})()
        controller.pytest_handlecrashitem("t.py::test_x", report, None)
        assert report.longrepr.startswith("Hard timeout: t.py::test_x exceeded")
        # An ordinary crash of another test keeps xdist's message.
        other = type("Report", (), {"longrepr": "crashed", "node": report.node})()
        controller.pytest_handlecrashitem("t.py::test_y", other, None)
        assert other.longrepr == "crashed"
    finally:
        victim.kill()
        victim.wait()


def test_limit_of_reads_the_marker():
    class Item:
        nodeid = "t.py::test"

        def __init__(self, marker):
            self.marker = marker

        def get_closest_marker(self, name):
            return self.marker

    assert hard.limit_of(Item(None), 300.0) == 300.0
    assert hard.limit_of(Item(pytest.mark.timeout(900).mark), 300.0) == 900.0
    assert hard.limit_of(Item(pytest.mark.timeout(seconds=5).mark), 300.0) == 5.0
    with pytest.raises(pytest.UsageError):
        hard.limit_of(Item(pytest.mark.timeout(-1).mark), 300.0)
