"""Explicit timing discovery reports child execution, never CPU-slot waiting."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
from types import SimpleNamespace

import pytest

ROOT = Path(__file__).resolve().parents[4]


@pytest.fixture
def runner(monkeypatch):
    spec = importlib.util.spec_from_file_location(
        "suite_timing_pool", ROOT / "just/testing/suite_timing.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    # Tooling can run in an existing environment while this worktree's .venv
    # is empty. The real subprocess check must use that same interpreter too.
    monkeypatch.setattr(module, "PY", Path(sys.executable))
    return module


def test_bela_timing_uses_admitted_child_execution_not_start_line_arrival(
    runner, monkeypatch
):
    calls = []

    def admitted(command, **options):
        calls.append((command, options))
        return SimpleNamespace(
            stdout='START test_case\nTIMES {"test_case": 0.125}\nRESULTS {}\n',
        )

    monkeypatch.setattr(runner.slots, "run", admitted)
    assert runner.bela_times("core/tests/test_arit.py", ["test_case"]) == {
        "test_case": 0.125
    }
    assert calls[0][0][-2:] == ["--only", "test_case"]
    assert calls[0][1]["env"]["PYTHONHASHSEED"] == "0"
    assert calls[0][1]["check"] is True


def test_missing_execution_timings_fail_instead_of_inventing_wait_times(
    runner, monkeypatch
):
    monkeypatch.setattr(
        runner.slots,
        "run",
        lambda *a, **kw: SimpleNamespace(stdout="START test_case\nRESULTS {}"),
    )
    with pytest.raises(RuntimeError, match="actual execution timings"):
        runner.bela_times("core/tests/test_arit.py")


def test_sympy_reference_timing_also_uses_its_own_admitted_child(
    runner, monkeypatch, tmp_path
):
    calls = []
    monkeypatch.setattr(
        runner.slots,
        "run",
        lambda command, **options: (
            calls.append((command, options))
            or SimpleNamespace(stdout='{"test_case": 0.25}\n')
        ),
    )
    file = tmp_path / "test_case.py"
    assert runner.sympy_times(file, ["test_case"]) == {"test_case": 0.25}
    assert calls[0][0][-2:] == [str(file), "test_case"]
    assert calls[0][1]["cwd"] == tmp_path
    assert calls[0][1]["env"]["PYTHONHASHSEED"] == "0"


def test_real_admitted_subprocess_guard_does_not_require_pythonpath(
    runner, monkeypatch, cpu_pool
):
    monkeypatch.delenv("PYTHONPATH", raising=False)
    with cpu_pool.released():
        timings = runner.bela_times(
            "core/tests/test_arit.py", ["test_Add_Mul_is_finite"]
        )
    assert set(timings) == {"test_Add_Mul_is_finite"}
    assert timings["test_Add_Mul_is_finite"] >= 0
