"""Runner and bela preloading must preserve fresh bela state and failure recovery."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
import os
import random
import subprocess
import tempfile
import zlib
from contextlib import nullcontext
from types import SimpleNamespace

import pytest
import slots
from _suite_process import SympyPreloader, supported

ROOT = Path(__file__).resolve().parents[4]


def run_isolated(nodeid, name):
    """Delegate the test's already-held CPU unit to a cold pytest process.

    Do NOT release the ancestor unit and queue again in the session's shared
    pool: long-running sibling tests/guards can take it before the child does.
    That unbounded admission wait used to consume the 180s execution timeout.
    The private one-unit pool borrows (never expands) the ancestor's reservation;
    the child's own released()/worker_slot() handoffs stay inside that pool.
    No parent environment or session-pool capacity is changed.
    """
    with tempfile.TemporaryDirectory(prefix="bela-startup-unit-") as local:
        env = slots.environment(1)
        env.update(
            BELA_STARTUP_TEST_CHILD=name,
            PYTHONHASHSEED="0",
            BELA_SLOTS_LOCAL=local,
            BELA_SLOTS_MAX="1",
        )
        result = subprocess.run(
            [sys.executable, "-m", "pytest", "-q", nodeid],
            cwd=ROOT,
            env=env,
            capture_output=True,
            text=True,
            check=False,
            timeout=180,
        )
    assert result.returncode == 0, result.stdout + result.stderr


@pytest.fixture
def isolated_preloader(request):
    """Use a fresh parent, not the long-lived xdist parent's global server.

    The full suite has already run arbitrary native imports and process
    tests in that parent. Never retry startup EOFErrors: run every original
    assertion in a fresh interpreter and propagate all failures instead.
    """
    if os.environ.get("BELA_STARTUP_TEST_CHILD") == request.node.name:
        return True
    run_isolated(request.node.nodeid, request.node.name)
    return False  # The subprocess performed the test, not the dirty parent.


@pytest.fixture
def suite():
    spec = importlib.util.spec_from_file_location(
        "startup_suite", ROOT / "bench/sympy_suite.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.mark.skipif(
    not supported(), reason="forkserver unavailable (ordinary subprocess fallback)"
)
def test_preloading_preserves_isolation_execution_hash_seed_and_outcomes(
    suite, cpu_pool, tmp_path, isolated_preloader
):
    if not isolated_preloader:
        return
    marker = tmp_path / "executed"
    source = f"""from sympy import Symbol

def test_fresh():
    import builtins, gc, os, sys, weakref
    import sympy_bela.sympy as sympy_bela
    assert gc.isenabled()
    class Cycle:
        pass
    cycle = Cycle()
    cycle.self = cycle
    reference = weakref.ref(cycle)
    del cycle
    gc.collect()
    assert reference() is None
    runner = sys.modules.get("sympy_suite")
    if runner is not None:
        assert not hasattr(runner, "__guard_test_state")
        assert not runner.TIMES and not runner.FILE_METRICS
        runner.__guard_test_state = True
    assert Symbol is sympy_bela.Symbol
    assert not hasattr(sympy_bela, "__guard_test_state")
    assert not hasattr(builtins, "__guard_test_state")
    sympy_bela.__guard_test_state = True
    builtins.__guard_test_state = True
    from sympy_bela._random import rng
    with open({str(marker)!r}, "a") as file:
        file.write(str(os.getpid()) + ":" + str(hash("bela-suite-preload")) + ":" + str(gc.get_freeze_count()) + ":" + repr(rng.random()) + "\\n")
"""
    files = []
    for name in ["first", "second"]:
        path = tmp_path / f"{name}.py"
        path.write_text(source)
        files.append(str(path))
    selected = {path: ["test_fresh", "test_missing"] for path in files}
    outcomes, hashes = [], []
    expected_draw = random.Random(zlib.crc32(b"test_fresh")).random()
    fresh_freeze_count = int(
        subprocess.check_output(
            [sys.executable, "-c", "import gc; print(gc.get_freeze_count())"]
        )
    )
    for backend in ["subprocess", "forkserver"]:
        marker.unlink(missing_ok=True)
        with cpu_pool.released():
            result = suite.run_files(
                files, selected=selected, jobs=2, startup=backend, history={}
            )
        assert all(row["test_fresh"] == "pass" for row in result.values()), result
        assert all(
            row["test_missing"].startswith("fail: requested test")
            for row in result.values()
        )
        assert suite.STARTUP_BACKEND == backend
        rows = [row.split(":") for row in marker.read_text().splitlines()]
        assert len(rows) == 2 and len({row[0] for row in rows}) == 2
        # Each test's bela random generators are seeded from its name, so
        # its draws don't depend on the server or on earlier tests.
        assert {row[3] for row in rows} == {repr(expected_draw)}
        # Only the forkserver freezes a preloaded heap. (A fresh 3.12
        # interpreter already has frozen objects; later ones have none.)
        assert {int(row[2]) > fresh_freeze_count for row in rows} == {
            backend == "forkserver"
        }
        hashes.append({row[1] for row in rows})
        outcomes.append(result)
    assert outcomes[0] == outcomes[1]
    assert hashes[0] == hashes[1] and len(hashes[0]) == 1
    assert suite.PRELOAD_INFO["sympy"] and suite.PRELOAD_INFO["testing"]
    # bela is preloaded only when the server stays single-threaded.
    assert suite.PRELOAD_INFO["sympy_bela"]
    assert suite.PRELOAD_INFO["bela_preload"]["safe"]
    assert suite.PRELOAD_INFO["bela_preload"]["threads"] == 1
    assert suite.PRELOAD_INFO["runner"]
    assert suite.PRELOAD_INFO["runner_pristine"]


@pytest.mark.skipif(not supported(), reason="forkserver unavailable")
def test_preloaded_timeout_retains_progress_and_native_output(
    suite, cpu_pool, tmp_path, isolated_preloader
):
    if not isolated_preloader:
        return
    script = tmp_path / "hang.py"
    script.write_text(
        "import os\nfrom threading import Event\n"
        'os.write(2, b"native stderr\\n")\nprint("START test_hung", flush=True)\n'
        "Event().wait()\n"
    )
    launcher = SympyPreloader()
    with cpu_pool.released(), suite.worker_slot():
        launcher.start()
        # The forkserver is already warm. This deadline covers only launching
        # the file child and its deliberately blocked request.
        with pytest.raises(subprocess.TimeoutExpired) as error:
            launcher.run(str(script), "unused", (), None, dict(os.environ), timeout=2)
    assert b"START test_hung" in error.value.stdout
    assert b"native stderr" in error.value.stderr


def test_unsupported_platform_falls_back_without_skipping_work(
    suite, monkeypatch, tmp_path
):
    import _suite_process

    monkeypatch.setattr(_suite_process, "supported", lambda: False)
    monkeypatch.setattr(suite, "sympy_root", lambda: tmp_path)
    calls = []
    monkeypatch.setattr(
        suite, "run_file", lambda path, only: calls.append(path) or {"test": "pass"}
    )
    assert suite.run_files(["file"], jobs=1, startup="auto") == {
        "file": {"test": "pass"}
    }
    assert calls == ["file"] and suite.STARTUP_BACKEND == "subprocess"
    with pytest.raises(RuntimeError, match="unavailable"):
        suite.run_files(["file"], startup="forkserver")


def test_unsafe_preload_falls_back_without_hiding_failures(
    suite, monkeypatch, tmp_path
):
    import _suite_process

    monkeypatch.setattr(_suite_process, "supported", lambda: True)

    def unsafe(self):
        raise RuntimeError("unsafe preload state")

    monkeypatch.setattr(_suite_process.SympyPreloader, "start", unsafe)
    monkeypatch.setattr(suite, "worker_slot", nullcontext)
    monkeypatch.setattr(suite, "sympy_root", lambda: tmp_path)
    monkeypatch.setattr(
        suite, "run_file", lambda path, only: {"test": "fail: expected"}
    )
    assert suite.run_files(["file"], jobs=1, startup="auto") == {
        "file": {"test": "fail: expected"}
    }
    assert suite.STARTUP_BACKEND == "subprocess"
    assert "unsafe" in suite.PRELOAD_INFO["fallback"]


@pytest.mark.parametrize("outcome", ["pass", "fail", "timeout"])
def test_cold_child_borrows_reserved_unit_not_busy_session_pool(
    monkeypatch, tmp_path, outcome
):
    ancestor = tmp_path / "busy-session"
    ancestor.mkdir()
    monkeypatch.setenv("BELA_SLOTS", "4")
    monkeypatch.setenv("BELA_SLOTS_LOCAL", str(ancestor))
    monkeypatch.setenv("BELA_SLOTS_MAX", "6")
    monkeypatch.setenv("PYTHONHASHSEED", "17")
    # Model an exhausted session pool. Even if every sibling keeps its unit,
    # the isolated child must be able to acquire the unit reserved for it.
    names = [f"slot{i}.lock" for i in range(4)]
    held = slots.Held(slots._take(ancestor, names, 4))
    assert len(held.slots) == 4
    paths = []
    expired = subprocess.TimeoutExpired("cold pytest", 180)

    def child(command, **options):
        assert command == [sys.executable, "-m", "pytest", "-q", "module::case"]
        assert options["timeout"] == 180
        assert options["cwd"] == ROOT
        assert options["capture_output"] and options["text"]
        assert options["check"] is False
        env = options["env"]
        local = Path(env["BELA_SLOTS_LOCAL"])
        paths.append(local)
        assert local != ancestor and local.is_dir()
        assert env["BELA_SLOTS"] == env["BELA_SLOTS_MAX"] == "1"
        assert env["PYTHONHASHSEED"] == "0"
        assert env["BELA_STARTUP_TEST_CHILD"] == "case"
        assert env["CARGO_BUILD_JOBS"] == "1"
        assert env["OMP_NUM_THREADS"] == "1"
        assert slots._locked(ancestor, names) == names
        # The child has a usable lease while the ancestor's claim stays held;
        # no retry, scheduler race, additional global unit or sleeping needed.
        borrowed = slots.Held(slots._take(local, ["slot0.lock"], 1))
        try:
            assert len(borrowed.slots) == 1
        finally:
            borrowed.release()
        if outcome == "timeout":
            raise expired
        return SimpleNamespace(
            returncode=outcome == "fail", stdout="child stdout", stderr="child stderr"
        )

    monkeypatch.setattr(subprocess, "run", child)
    try:
        if outcome == "fail":
            with pytest.raises(AssertionError, match="child stdoutchild stderr"):
                run_isolated("module::case", "case")
        elif outcome == "timeout":
            with pytest.raises(subprocess.TimeoutExpired) as error:
                run_isolated("module::case", "case")
            assert error.value is expired
        else:
            run_isolated("module::case", "case")
        assert len(paths) == 1 and not paths[0].exists()
        assert os.environ["BELA_SLOTS_LOCAL"] == str(ancestor)
        assert os.environ["BELA_SLOTS"] == "4"
        assert os.environ["BELA_SLOTS_MAX"] == "6"
        assert os.environ["PYTHONHASHSEED"] == "17"
    finally:
        held.release()
