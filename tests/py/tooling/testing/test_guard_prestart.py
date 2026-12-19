"""Prestarted upstream guard runs: the guards' fixtures get the same run's
results, wait for it to finish, and fall back to running it themselves."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
import json
import subprocess
import threading
import time

import guard_runs
import pytest

ROOT = Path(__file__).resolve().parents[4]
PARAMS = {"slow": True, "mode": "guarded", "only": []}


def prestart(directory, compute, params=PARAMS):
    started = threading.Event()

    def run():
        def slow():
            started.set()
            return compute()

        guard_runs.run_prestarted("suite", directory, params, slow)

    thread = threading.Thread(target=run)
    thread.start()
    assert started.wait(10)
    return thread


def test_fixture_waits_for_the_prestarted_run(tmp_path, monkeypatch):
    monkeypatch.setenv(guard_runs.PRESTART, str(tmp_path))
    release = threading.Event()

    def compute():
        assert release.wait(10)
        return {"a.py": {"test_x": "pass"}}

    thread = prestart(tmp_path, compute)
    got = []
    waiter = threading.Thread(
        target=lambda: got.append(
            guard_runs.obtain("suite", PARAMS, lambda: pytest.fail("ran twice"))
        )
    )
    waiter.start()
    time.sleep(0.3)
    assert not got  # still running: the fixture waits for it
    release.set()
    waiter.join(10)
    thread.join(10)
    assert got == [{"a.py": {"test_x": "pass"}}]


def test_other_options_run_in_the_fixture(tmp_path, monkeypatch):
    monkeypatch.setenv(guard_runs.PRESTART, str(tmp_path))
    prestart(tmp_path, lambda: {"prestarted": {}}).join(10)
    other = dict(PARAMS, slow=False)
    assert guard_runs.obtain("suite", other, lambda: {"here": {}}) == {"here": {}}


def test_without_a_prestart_the_fixture_runs_it(monkeypatch):
    monkeypatch.delenv(guard_runs.PRESTART, raising=False)
    assert guard_runs.obtain("suite", PARAMS, lambda: {"here": {}}) == {"here": {}}


def test_runner_failures_reach_the_fixture(tmp_path, monkeypatch):
    monkeypatch.setenv(guard_runs.PRESTART, str(tmp_path))

    def fail():
        raise guard_runs.GuardRunError("runner failed (exit 3)", "its output")

    prestart(tmp_path, fail).join(10)
    with pytest.raises(guard_runs.GuardRunError) as error:
        guard_runs.obtain("suite", PARAMS, lambda: pytest.fail("ran twice"))
    assert str(error.value) == "runner failed (exit 3)"
    assert error.value.output == "its output"
    prestart(tmp_path, lambda: 1 / 0).join(10)
    with pytest.raises(guard_runs.GuardRunError, match="ZeroDivisionError"):
        guard_runs.obtain("suite", PARAMS, lambda: pytest.fail("ran twice"))


def test_a_run_that_died_fails_instead_of_hanging(tmp_path, monkeypatch):
    monkeypatch.setenv(guard_runs.PRESTART, str(tmp_path))
    (tmp_path / "suite.started").write_text(json.dumps(PARAMS))
    with pytest.raises(guard_runs.GuardRunError, match="died"):
        guard_runs.obtain("suite", PARAMS, lambda: pytest.fail("ran twice"))


@pytest.fixture
def python_runner(monkeypatch):
    spec = importlib.util.spec_from_file_location(
        "python_runner_prestart", ROOT / "just" / "testing/test_python.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    monkeypatch.setattr(module, "project_python", lambda env: "venv-python")
    return module


def test_runner_prestarts_both_guards_with_the_sessions_options(
    python_runner, monkeypatch
):
    started = python_runner.started = []

    class Process:
        def __init__(self, cmd, cwd, env):
            started.append((cmd, env))

    monkeypatch.setattr(python_runner.subprocess, "Popen", Process)
    env = {"PATH": "p"}
    python_runner.prestart_guards(env, ["--slow", "--sympy-suite-mode=full"])
    (suite, suite_env), (doctests, doctests_env) = python_runner.started
    run_id = env["BELA_REFERENCE_RUN_ID"]
    directory = str(ROOT / "target" / "test-metrics" / run_id / "guards")
    assert env[guard_runs.PRESTART] == directory
    assert suite_env is env and doctests_env is env
    assert env["SYMPY_GROUND_TYPES"] == "python"
    script = str(ROOT / "just" / "testing/_guard_prestart.py")
    assert suite == [
        "venv-python",
        script,
        "suite",
        directory,
        "--run-id",
        run_id,
        "--mode",
        "full",
        "--slow",
    ]
    assert doctests == ["venv-python", script, "doctests", directory]
    python_runner.started.clear()
    override = {"SYMPY_GROUND_TYPES": "flint"}
    python_runner.prestart_guards(override, [])
    suite, suite_env = python_runner.started[0]
    assert suite_env["SYMPY_GROUND_TYPES"] == "flint"
    assert suite[-2:] == ["--mode", "guarded"]


def test_runner_stops_runs_pytest_never_waited_for(python_runner):
    hung = subprocess.Popen(
        [python_runner.sys.executable, "-c", "import time; time.sleep(60)"]
    )
    started = time.monotonic()
    python_runner.finish([hung], grace=0.2)
    assert hung.returncode is not None and time.monotonic() - started < 30


def test_runner_prestarts_only_the_named_guards(python_runner, monkeypatch):
    started = []

    class Process:
        def __init__(self, cmd, cwd, env):
            started.append(cmd[2])

    monkeypatch.setattr(python_runner.subprocess, "Popen", Process)
    for value, names in (("suite", ["suite"]), ("doctests", ["doctests"])):
        started.clear()
        env = {}
        python_runner.prestart_guards(env, [], python_runner.guard_names(value))
        assert started == names
        listed = Path(env[guard_runs.PRESTART]) / "started.json"
        assert json.loads(listed.read_text()) == names
    started.clear()
    env = {}
    assert (
        python_runner.prestart_guards(env, [], python_runner.guard_names("none")) == []
    )
    assert started == [] and env["BELA_REFERENCE_RUN_ID"]


def test_unknown_guard_name_is_rejected(python_runner):
    with pytest.raises(SystemExit):
        python_runner.guard_names("suite,bogus")


def test_a_guard_not_prestarted_computes_its_own(tmp_path, monkeypatch):
    (tmp_path / "started.json").write_text(json.dumps(["suite"]))
    monkeypatch.setenv(guard_runs.PRESTART, str(tmp_path))
    # Without the listing this would wait for a doctests run that never starts.
    assert guard_runs.obtain("doctests", {}, lambda: "computed") == "computed"


def test_quick_prestarts_the_guards_its_tests_include():
    spec = importlib.util.spec_from_file_location(
        "test_quick", ROOT / "just" / "testing/test_quick.py"
    )
    quick = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(quick)
    assert quick.guards_to_prestart(None) == "suite,doctests"
    assert quick.guards_to_prestart(["sets"]) == "suite"
    assert quick.guards_to_prestart([]) == "doctests"
    assert quick.infer_targets({"python/sympy_bela/sets/sets.py"}) == ["sets"]
    assert quick.infer_targets({"tests/py/sets/test_x.py"}) == []
    guide_files = {"docs/guide/getting-started.md", "README.md", "python/README.md"}
    assert quick.infer_targets(guide_files) == []
    assert quick.selection(["docs"]) == (["tests/py/docs"], {})
    paths, env = quick.selection(["docs", "sets"])
    assert paths.count("tests/py/docs") == 1 and env["SYMPY_SUITE_ONLY"] == "sets"
    paths, env = quick.selection([], files=guide_files)
    assert "tests/py/docs" in paths and not env
    files = {
        "crates/bela-native-discrete/src/ops/sets.rs",
        "python/sympy_bela/sets/sets.py",
    }
    assert quick.infer_targets(files) is None
    assert quick.shared_files(files) == ["crates/bela-native-discrete/src/ops/sets.rs"]


def test_prestart_uses_the_same_slow_scope_as_pytest(python_runner, tmp_path):
    guards = ["suite", "doctests"]
    assert python_runner.scheduled_guards({}, [], guards) == []
    assert python_runner.scheduled_guards({}, ["--slow"], guards) == guards
    selected = "tests/py/guards/test_sympy_suite.py::test_still_passes"
    assert python_runner.scheduled_guards({}, [selected], guards) == ["suite"]
    (tmp_path / "python-slow-files.json").write_text(
        '["tests/py/guards/test_sympy_doctests.py"]\n', encoding="utf-8"
    )
    env = {"BELA_GATE_RUN_DIR": str(tmp_path)}
    assert python_runner.scheduled_guards(env, [], guards) == ["doctests"]
