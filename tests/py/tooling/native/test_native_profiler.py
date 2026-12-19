"""Repeat profiling reuses the assertion-preserving matched runner."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
from contextlib import nullcontext

import pytest


@pytest.fixture
def profiler(monkeypatch, tmp_path):
    root = Path(__file__).resolve().parents[4]
    monkeypatch.syspath_prepend(str(root / "just"))
    spec = importlib.util.spec_from_file_location(
        "native_profiler", root / "just/benchmarks/profile_sympy_test.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    monkeypatch.setattr(module, "ROOT", tmp_path)
    monkeypatch.setattr(module.slots, "allot", lambda *a: nullcontext(1))
    return module


@pytest.mark.parametrize("repeat", [0, -1])
def test_invalid_repeat_rejected(profiler, monkeypatch, repeat):
    monkeypatch.setattr(
        profiler.sys,
        "argv",
        ["profile", "core/tests/test_example.py", "test_case", "--repeat", str(repeat)],
    )
    with pytest.raises(SystemExit) as exc:
        profiler.main()
    assert exc.value.code == 2
