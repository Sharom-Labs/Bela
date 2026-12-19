"""External tests must exercise native imports, not the kept oracle helpers."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import ast
import importlib.util
import json
import os
import subprocess

import pytest

ROOT = Path(__file__).resolve().parents[4]
SPEC = importlib.util.spec_from_file_location(
    "external_redirect", ROOT / "bench/_sympy_redirect.py"
)
REDIRECT = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(REDIRECT)


def test_transport_changes_only_import_module_names():
    source = """from sympy.external import import_module
from sympy.testing.pytest import warns

def test_example():
    assert import_module("sys").__name__ == "sys"
"""
    tree = REDIRECT.native_external_test_source(
        "external/tests/test_importtools.py", source
    )
    assert tree.body[0].module == "sympy_bela.sympy.external"
    assert tree.body[1].module == "sympy.testing.pytest"
    original = ast.parse(source)
    assert ast.dump(tree.body[2], include_attributes=True) == ast.dump(
        original.body[2], include_attributes=True
    )
    tree.body[0].module = "sympy.external"
    assert ast.dump(tree, include_attributes=True) == ast.dump(
        original, include_attributes=True
    )


def test_unreviewed_external_tests_are_not_redirected():
    assert (
        REDIRECT.native_external_test_source(
            "external/tests/test_gmpy.py", "not even python"
        )
        is None
    )


def test_transport_rejects_missing_native_import():
    with pytest.raises(ValueError, match="no native import"):
        REDIRECT.native_external_test_source(
            "external/tests/test_importtools.py", "assert True"
        )


@pytest.mark.parametrize("engine", ["sympy_bela", "sympy"])
def test_suite_native_failure_witness(engine):
    script = """
import sys
sys.path.insert(0, 'bench')
import sympy_bela.sympy.external as package
import sympy_bela.sympy.external.importtools as tools

def witness(*args, **kwargs):
    raise RuntimeError('native optional-import witness')

package.import_module = tools.import_module = witness
import sympy_suite
sympy_suite.child('external/tests/test_importtools.py', engine=sys.argv[1])
"""
    result = subprocess.run(
        [sys.executable, "-c", script, engine],
        cwd=ROOT,
        env=dict(os.environ, PYTHONHASHSEED="0"),
        capture_output=True,
        text=True,
        check=True,
    )
    rows = [
        json.loads(line.removeprefix("RESULTS "))
        for line in result.stdout.splitlines()
        if line.startswith("RESULTS ")
    ]
    assert len(rows) == 1
    assert len(rows[0]) == 4
    if engine == "sympy_bela":
        assert all(
            "native optional-import witness" in value for value in rows[0].values()
        )
    else:
        assert set(rows[0].values()) == {"pass"}


def test_pytest_loader_native_failure_witness():
    script = """
import runpy, sys
import sympy_bela.sympy.external as package
import sympy_bela.sympy.external.importtools as tools

def witness(*args, **kwargs):
    raise RuntimeError('native optional-import witness')

package.import_module = tools.import_module = witness
sys.argv = ['sympy_pytest.py', 'external/tests/test_importtools.py']
runpy.run_path('just/reference/sympy_pytest.py', run_name='__main__')
"""
    result = subprocess.run(
        [sys.executable, "-c", script],
        cwd=ROOT,
        env=dict(os.environ, PYTHONHASHSEED="0"),
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 1
    assert "4 failed" in result.stdout
    assert "native optional-import witness" in result.stdout


@pytest.mark.parametrize("engine", ["sympy_bela", "sympy"])
def test_pythonmpq_suite_native_failure_witness(engine):
    script = """
import sys
sys.path.insert(0, 'bench')
import sympy_bela.sympy.external.pythonmpq as module

def witness(*args, **kwargs):
    raise RuntimeError('native rational-constructor witness')

module.PythonMPQ = witness
import sympy_suite
sympy_suite.child('external/tests/test_pythonmpq.py', engine=sys.argv[1])
"""
    result = subprocess.run(
        [sys.executable, "-c", script, engine],
        cwd=ROOT,
        env=dict(os.environ, PYTHONHASHSEED="0"),
        capture_output=True,
        text=True,
        check=True,
    )
    rows = [
        json.loads(line.removeprefix("RESULTS "))
        for line in result.stdout.splitlines()
        if line.startswith("RESULTS ")
    ]
    assert len(rows) == 1
    assert set(rows[0]) == {"test_PythonMPQ"}
    if engine == "sympy_bela":
        assert "native rational-constructor witness" in rows[0]["test_PythonMPQ"]
    else:
        assert rows[0]["test_PythonMPQ"] == "pass"
