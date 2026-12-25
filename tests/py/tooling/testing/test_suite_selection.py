"""Guarded-only execution must retain failures, order, and timeout recovery."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
import json
import subprocess
import types
from contextlib import nullcontext
from types import SimpleNamespace

import pytest

ROOT = Path(__file__).resolve().parents[4]
spec = importlib.util.spec_from_file_location(
    "selection_suite", ROOT / "bench" / "sympy_suite.py"
)
suite = importlib.util.module_from_spec(spec)
spec.loader.exec_module(suite)


def test_selection_keeps_definition_order_and_reports_missing():
    first, second = lambda: None, lambda: None
    module = SimpleNamespace(
        test_first=first, helper=lambda: None, test_second=second, test_not_callable=3
    )
    selected, missing = suite.select_tests(
        module, ["test_second", "test_missing", "test_not_callable", "test_first"]
    )
    assert list(selected) == ["test_first", "test_second"]
    assert set(missing) == {"test_missing", "test_not_callable"}
    assert all(value.startswith("fail:") for value in missing.values())
    assert suite.select_tests(module, [])[0] == {}
    assert list(suite.select_tests(module, None)[0]) == ["test_first", "test_second"]


@pytest.mark.parametrize("previous_matches", [True, False])
def test_append_only_differences_can_record_a_new_first_failure(
    tmp_path, monkeypatch, previous_matches
):
    import guard_runs

    monkeypatch.setattr(guard_runs, "GUARDS", tmp_path)
    node = "example.py::test_example"
    old, new = "fail: AssertionError: old", "fail: AssertionError: new"
    ledger = tmp_path / "sympy_suite_differences.txt"
    previous = old if previous_matches else "fail: AssertionError: not the old result"
    ledger.write_text(
        f"{node}\tdocs/known-differences/old.md\t{json.dumps(old)}\tOld reason.\n"
        f"{node}\tdocs/known-differences/new.md\t"
        f"{json.dumps({'previous': previous, 'current': new})}\tNew reason.\n",
        encoding="utf-8",
    )
    if not previous_matches:
        with pytest.raises(ValueError, match="invalid superseded failure"):
            guard_runs.suite_differences()
        return
    differences = guard_runs.suite_differences()
    assert guard_runs.guard_failure(node, new, differences) is None
    assert "New reason." in guard_runs.guard_failure(node, old, differences)


def test_runner_propagates_selection_and_recovers_timeout(monkeypatch):
    commands = []

    def run(cmd, **kwargs):
        commands.append(cmd)
        if len(commands) == 1:
            raise subprocess.TimeoutExpired(cmd, 600, output=b"START test_hung\n")
        return SimpleNamespace(
            stdout='TIMES {"test_ok": 0.1}\nRESULTS {"test_ok": "pass"}\n', stderr=""
        )

    monkeypatch.setattr(suite, "worker_slot", nullcontext)
    monkeypatch.setattr(suite.subprocess, "run", run)
    result = suite.run_file("example.py", ["test_hung", "test_ok"])
    assert result["test_hung"].startswith("fail: hung")
    assert result["test_ok"] == "pass"
    for cmd in commands:
        start = cmd.index("--only")
        assert cmd[start + 1 : start + 3] == ["test_hung", "test_ok"]
    assert commands[-1][-2:] == ["--skip", "test_hung"]
    attempts = suite.FILE_METRICS["example.py"]["attempts"]
    assert len(attempts) == 2
    assert attempts[0]["finished_seconds"] <= attempts[1]["waiting_seconds"]


@pytest.mark.parametrize("only", [None, []])
def test_empty_selection_is_not_full_file(monkeypatch, only):
    commands = []

    def run(cmd, **kwargs):
        commands.append(cmd)
        return SimpleNamespace(stdout="RESULTS {}\n", stderr="")

    monkeypatch.setattr(suite, "worker_slot", nullcontext)
    monkeypatch.setattr(suite.subprocess, "run", run)
    assert suite.run_file("example.py", only) == {}
    assert ("--only" in commands[0]) == (only is not None)


def test_file_mapping_supports_full_file_fallback(tmp_path, monkeypatch):
    calls = []
    monkeypatch.setattr(suite, "sympy_root", lambda: tmp_path)
    monkeypatch.setattr(
        suite, "run_file", lambda f, only: calls.append((f, only)) or {}
    )
    assert suite.run_files(
        ["a", "b"], jobs=1, selected={"a": ["test_a"], "b": None}, startup="subprocess"
    ) == {"a": {}, "b": {}}
    assert calls == [("a", ["test_a"]), ("b", None)]


def test_real_child_reports_missing_name(cpu_pool):
    # Parent gives up its token while the subprocess holds one (also works
    # when the pool has only a single slot).
    with cpu_pool.released():
        result = suite.run_file("core/tests/test_symbol.py", ["test_DOES_NOT_EXIST"])
    assert result["test_DOES_NOT_EXIST"].startswith("fail: requested test")
    assert set(result) == {"test_DOES_NOT_EXIST"}


def test_scheduling_uses_selected_history_without_changing_results_order(
    tmp_path, monkeypatch
):
    calls = []
    monkeypatch.setattr(suite, "sympy_root", lambda: tmp_path)
    monkeypatch.setattr(
        suite,
        "run_file",
        lambda file, only: calls.append((file, only)) or {"test": "pass"},
    )
    selected = {"fast": ["test"], "slow": ["test"]}
    history = {"fast": {"test": 0.1, "unselected": 1000}, "slow": {"test": 20.0}}
    result = suite.run_files(
        ["fast", "slow"],
        jobs=1,
        selected=selected,
        history=history,
        startup="subprocess",
    )
    assert calls == [("slow", ["test"]), ("fast", ["test"])]
    assert list(result) == ["fast", "slow"]
    assert all(row == {"test": "pass"} for row in result.values())
    assert suite.file_priority("fast", tmp_path, None, history) == 1000.1


def test_scheduling_handles_missing_and_invalid_history(tmp_path):
    (tmp_path / "new").write_text("x" * 1000)
    assert suite.file_priority("new", tmp_path, None, {}) == 0.01
    history = {"new": {"a": float("nan"), "b": -1, "c": "bad", "d": 2.0}}
    assert suite.file_priority("new", tmp_path, None, history) == 2.0
    assert suite.file_priority("missing", tmp_path, None, {}) == 0


def test_file_metrics_separate_wait_from_child_without_rerunning(monkeypatch):
    calls = []
    monkeypatch.setattr(suite, "worker_slot", nullcontext)
    monkeypatch.setattr(
        suite.subprocess,
        "run",
        lambda command, **kwargs: (
            calls.append(command)
            or SimpleNamespace(
                stdout='TIMES {"test": 0.1}\nRESULTS {"test": "pass"}\n', stderr=""
            )
        ),
    )
    assert suite.run_file("metrics", ["test"]) == {"test": "pass"}
    assert len(calls) == 1
    metrics = suite.FILE_METRICS["metrics"]
    assert metrics["wall_seconds"] >= metrics["child_seconds"] >= 0
    assert metrics["pool_wait_seconds"] >= 0
    assert metrics["queued_seconds"] <= metrics["started_seconds"]
    assert metrics["queue_wait_seconds"] >= 0
    assert len(metrics["attempts"]) == 1
    attempt = metrics["attempts"][0]
    assert metrics["started_seconds"] <= attempt["waiting_seconds"]
    assert attempt["waiting_seconds"] <= attempt["acquired_seconds"]
    assert attempt["acquired_seconds"] <= attempt["finished_seconds"]
    assert attempt["finished_seconds"] <= metrics["finished_seconds"]


def test_fallback_manifest_requires_documented_reasons():
    manifest = json.loads(
        (
            Path(__file__).resolve().parents[4] / "tests/py/sympy_suite_full_files.json"
        ).read_text()
    )
    assert isinstance(manifest, dict)
    for file, reason in manifest.items():
        assert file.endswith(".py") and "/tests/" in file
        assert isinstance(reason, str) and reason.strip()


def test_root_shim_preserves_exports_and_lazy_missing_fallbacks(tmp_path, cpu_pool):
    import sympy
    import sympy_bela.sympy as sympy_bela

    # Callables real SymPy has and bela lacks: one for bela's lazy
    # fallback, one for the missing-name placeholder (which is called).
    lazy_name, missing_name = sorted(
        n
        for n in dir(sympy)
        if not n.startswith("_")
        and not hasattr(sympy_bela, n)
        and callable(getattr(sympy, n))
    )[:2]
    source = tmp_path / "test_root_exports.py"
    source.write_text(f"""
import sympy_bela.sympy as sympy_bela
import sympy

def test_exports():
    assert sympy.__name__ == 'sympy'
    assert sympy.__all__ == sympy_bela.__all__
    namespace = {{}}
    exec('from sympy import *', namespace)
    # SymPy's kept packages (utilities, testing, external) stay its own.
    kept = ('sympy.utilities', 'sympy.testing', 'sympy.external')
    for name in sympy_bela.__all__:
        if getattr(namespace[name], '__name__', '').startswith(kept):
            continue
        assert namespace[name] is getattr(sympy_bela, name), name
        assert getattr(sympy, name) is getattr(sympy_bela, name), name
    assert namespace['utilities'].__name__ == 'sympy.utilities'
    from sympy.core.basic import Basic
    assert Basic is sympy_bela.Basic

def test_fallbacks():
    marker = object()
    previous = getattr(sympy_bela, '__getattr__', None)
    def lazy(name):
        if name == {lazy_name!r}:
            return marker
        if previous is not None:
            return previous(name)
        raise AttributeError(name)
    sympy_bela.__getattr__ = lazy
    assert getattr(sympy, {lazy_name!r}) is marker
    assert not hasattr(sympy, '__guard_missing__')
    # As in SymPy: a name real SymPy doesn't have doesn't import, even
    # when bela has it.
    sympy_bela.guard_dynamic_root_export = marker
    try:
        from sympy import guard_dynamic_root_export
    except ImportError:
        pass
    else:
        raise AssertionError('a name SymPy lacks must not import')
    from sympy import {missing_name}
    try:
        {missing_name}()
    except NotImplementedError:
        pass
    else:
        raise AssertionError('missing exports must still fail when called')
""")
    with cpu_pool.released():
        result = suite.run_file(str(source), ["test_exports", "test_fallbacks"])
    assert result == {"test_exports": "pass", "test_fallbacks": "pass"}


@pytest.mark.slow
def test_guard_failure_quotes_the_edited_assertion(tmp_path):
    source = tmp_path / "test_adopted.py"
    source.write_text(
        "def test_changed():\n    assert 1 == 1\n    assert 3 == 3\n",
        encoding="utf-8",
    )
    result = subprocess.run(
        [
            sys.executable,
            "-c",
            r"""
import sys
from bench.sympy_suite import child
from just.reference.sympy_adoptions import TEST_EDITS
path = sys.argv[1]
edited = "# Review changed the line number; \u2028 is not a newline\n    assert 1 == 2"
TEST_EDITS[path] = {"test_changed": [("assert 1 == 1", edited)]}
child(path)
""",
            str(source),
        ],
        cwd=ROOT,
        text=True,
        capture_output=True,
        check=True,
        timeout=30,
    )
    results = next(
        json.loads(line.removeprefix("RESULTS "))
        for line in result.stdout.splitlines()
        if line.startswith("RESULTS ")
    )
    assert results == {"test_changed": "fail: AssertionError:  [line 3: assert 1 == 2]"}


def test_slow_file_splits_its_names_without_losing_any(tmp_path, monkeypatch):
    calls = []

    def run_file(f, only, key=None):
        calls.append((f, list(only), key))
        suite.TIMES[key or f] = {n: 1.0 for n in only}
        suite.FILE_METRICS[key or f] = {
            "wall_seconds": 1.0,
            "pool_wait_seconds": 0.5,
            "child_seconds": 1.0,
            "queued_seconds": 0.0,
            "started_seconds": float(len(calls)),
            "finished_seconds": float(len(calls)) + 1,
            "queue_wait_seconds": 0.0,
            "attempts": [{}],
        }
        return {n: "pass" for n in only}

    monkeypatch.setattr(suite, "sympy_root", lambda: tmp_path)
    monkeypatch.setattr(suite, "run_file", run_file)
    # Grant the 4 jobs asked for: inside pytest the allotment would otherwise
    # be this worker's own CPU slots, which may be fewer under load.
    monkeypatch.setattr(
        suite.slots, "allot", lambda jobs, label, **options: nullcontext(jobs)
    )
    names = ["test_a", "test_slow", "test_b", "test_c"]
    history = {"slow": {"test_a": 5.0, "test_slow": 20.0, "test_b": 5.0, "test_c": 1}}
    result = suite.run_files(
        ["slow", "small"],
        jobs=4,
        selected={"slow": names, "small": ["test"]},
        history=history,
        startup="subprocess",
    )
    assert result == {"slow": dict.fromkeys(names, "pass"), "small": {"test": "pass"}}
    slow = [only for f, only, key in calls if f == "slow"]
    assert len(slow) == 4 and sorted(n for only in slow for n in only) == sorted(names)
    # Each child keeps definition order; the slowest test starts first.
    assert slow[0] == ["test_slow"]
    assert all(only == sorted(only, key=names.index) for only in slow)
    assert suite.TIMES["slow"] == dict.fromkeys(names, 1.0)
    metrics = suite.FILE_METRICS["slow"]
    assert metrics["parts"] == 4 and len(metrics["attempts"]) == 4
    assert metrics["child_seconds"] == 4.0 and metrics["pool_wait_seconds"] == 2.0
    assert metrics["wall_seconds"] == metrics["finished_seconds"] - 1.0
    assert suite.split_names(names, history["slow"], 1) == [names]


def test_class_methods_run_with_fixtures_and_parameters():
    """Test-class methods are ``Class::method``, run as pytest runs them: a
    fresh instance, autouse and requested fixtures (a generator one torn
    down after), and class and method parameters."""
    log = []
    module = types.ModuleType("class_suite")

    @pytest.mark.parametrize("kind", ["a", "b"])
    class TestThing:
        @pytest.fixture(autouse=True)
        def _setup(self, kind):
            self.kind = kind

        @pytest.fixture()
        def resource(self):
            log.append("open")
            yield self.kind.upper()
            log.append("close")

        def test_uses_fixture(self, resource):
            log.append((self.kind, resource))

        @pytest.mark.parametrize("n", [1, 2])
        def test_parameters(self, n):
            log.append((self.kind, n))

        @staticmethod
        def test_static():
            log.append("static")

        def helper(self):
            raise AssertionError("not a test")

    TestThing.__module__ = module.__name__
    module.TestThing = TestThing
    module.test1 = lambda: log.append("test1")
    module.testing = lambda: None
    selected, _ = suite.select_tests(module, None)
    assert list(selected) == [
        "TestThing::test_uses_fixture",
        "TestThing::test_parameters",
        "TestThing::test_static",
        "test1",
    ]

    class Skipped(Exception):
        pass

    for fn in selected.values():
        suite.run_test(fn, SimpleNamespace(Skipped=Skipped))
    assert log == [
        "open", ("a", "A"), "close", "open", ("b", "B"), "close",
        ("a", 1), ("a", 2), ("b", 1), ("b", 2),
        "static", "static", "test1",
    ]  # fmt: skip


def test_class_skip_marks_skip_the_method():
    class Skipped(Exception):
        pass

    class TestSkipped:
        @pytest.mark.skipif(True, reason="no backend")
        def test_needs_backend(self):
            raise AssertionError("ran")

    test = suite.ClassTest(SimpleNamespace(), TestSkipped, "test_needs_backend")
    with pytest.raises(Skipped, match="no backend"):
        suite.run_test(test, SimpleNamespace(Skipped=Skipped))
