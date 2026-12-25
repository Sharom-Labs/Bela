"""A holder of k CPU slots uses about k cores:
the thread pools and compiler wrappers its command starts must not multiply them."""

# Repository paths for directly executed tooling scripts.
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
import slots


def test_local_budget_preserves_a_configured_compiler_wrapper(monkeypatch):
    monkeypatch.setenv("RUSTC_WRAPPER", "sccache")
    assert slots.environment(1)["RUSTC_WRAPPER"] == "sccache"


@pytest.mark.parametrize("k", [1, 2, 5])
def test_slot_environment_limits_nested_pools(k, monkeypatch):
    monkeypatch.setenv("CARGO_BUILD_JOBS", "64")
    for key in ("BELA_THREADS", "RAYON_NUM_THREADS", "OMP_NUM_THREADS"):
        monkeypatch.setenv(key, "64")
    monkeypatch.delenv("RUST_TEST_THREADS", raising=False)  # a cap, kept if set
    env = slots.environment(k)
    assert env["CARGO_BUILD_JOBS"] == env["BELA_SLOTS"] == str(k)
    assert env["RUST_TEST_THREADS"] == str(k)
    for key in slots.THREAD_LIMITS:
        assert env[key] == "1", key
    assert env["BELA_THREADS"] == "1"


def test_slot_environment_never_joins_a_foreign_jobserver(monkeypatch):
    monkeypatch.setenv("CARGO_MAKEFLAGS", "-j --jobserver-auth=3,4")
    monkeypatch.setenv("MAKEFLAGS", "-j8")
    env = slots.environment(2)
    assert "CARGO_MAKEFLAGS" not in env and "MAKEFLAGS" not in env


@pytest.mark.parametrize("checked", [False, True])
def test_local_subprocess_receives_budget_and_returns_exit_status(monkeypatch, checked):
    monkeypatch.setenv("CARGO_BUILD_JOBS", "64")
    monkeypatch.setenv("BELA_THREADS", "64")
    command = [
        sys.executable,
        "-c",
        (
            "import os; print(os.environ['CARGO_BUILD_JOBS'], os.environ['BELA_THREADS']); "
            "raise SystemExit(7)"
        ),
    ]
    options = {"want": 1, "capture_output": True, "text": True}
    if checked:
        with pytest.raises(subprocess.CalledProcessError) as failed:
            slots.run(command, check=True, **options)
        result = failed.value
    else:
        result = slots.run(command, **options)
    assert result.stdout == "1 1\n"
    assert result.returncode == 7


def test_orphaned_worker_exits():
    import os
    import threading

    import orphan_watch

    exited = threading.Event()
    codes = []

    def fake_exit(code):
        codes.append(code)
        exited.set()

    # A parent that is not ours: as if the controller had gone.
    watch = orphan_watch.start(parent=os.getppid() + 1, poll=0.01, exit=fake_exit)
    if watch is None:
        pytest.skip("no reparenting on Windows")
    assert exited.wait(5) and codes == [orphan_watch.EXIT_CODE]
    # A live parent is left alone.
    calm = orphan_watch.start(poll=0.01, exit=fake_exit)
    codes.clear()
    threading.Event().wait(0.1)
    calm.stop.set()
    assert codes == []
