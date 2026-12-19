"""CLI regression checks without mutating this process's SymPy imports."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
from types import SimpleNamespace

import pytest


def runner():
    spec = importlib.util.spec_from_file_location(
        "sympy_pytest_cli",
        (Path(__file__).resolve().parents[4] / "just/reference/sympy_pytest.py"),
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_reference_selection_and_exit_code(monkeypatch, tmp_path):
    module = runner()
    (tmp_path / "__init__.py").touch()
    source = tmp_path / "tests" / "test_example.py"
    source.parent.mkdir()
    source.write_text("class TestCase: pass\n")
    monkeypatch.setattr(
        module.importlib.util,
        "find_spec",
        lambda name: SimpleNamespace(origin=str(tmp_path / "__init__.py")),
    )
    calls = []

    def run(args):
        calls.append(args)
        return 7

    monkeypatch.setattr(pytest, "main", run)
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "sympy_pytest.py",
            "tests/test_example.py::TestCase",
            "--reference",
            "--pytest-args",
            "-k",
            "example",
        ],
    )
    with pytest.raises(SystemExit) as error:
        module.main()
    assert error.value.code == 7
    assert calls == [
        [
            "--noconftest",
            "-o",
            "addopts=",
            "-q",
            str(source) + "::TestCase",
            "-k",
            "example",
        ]
    ]


@pytest.mark.parametrize("selection", ["../escape.py", "missing.py"])
def test_invalid_test_path(monkeypatch, tmp_path, selection):
    module = runner()
    (tmp_path / "__init__.py").touch()
    monkeypatch.setattr(
        module.importlib.util,
        "find_spec",
        lambda name: SimpleNamespace(origin=str(tmp_path / "__init__.py")),
    )
    monkeypatch.setattr(sys, "argv", ["sympy_pytest.py", selection, "--reference"])
    with pytest.raises(SystemExit) as error:
        module.main()
    assert error.value.code == 2
