"""Quantum alias normalization must not depend on which peer imported first."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import os
import subprocess

import pytest

ROOT = Path(__file__).resolve().parents[4]
PROGRAM = r"""
import importlib
import importlib.util
from pathlib import Path
import sys
from types import SimpleNamespace

import sympy
import sympy_bela.sympy as sympy_bela

first, filename, fixture_path = sys.argv[1:]
importlib.import_module(first + '.physics.quantum.dagger')
other = 'sympy_bela' if first == 'sympy' else 'sympy'
assert other + '.physics.quantum.dagger' not in sys.modules
spec = importlib.util.spec_from_file_location('fixture_under_test', fixture_path)
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)
request = SimpleNamespace(module=SimpleNamespace(__file__=filename))
run = fixture._quantum_dagger_state.__wrapped__(request)
next(run)
from sympy_bela.sympy.functions.elementary.complexes import adjoint as ours
from sympy.functions.elementary.complexes import adjoint as theirs
wanted = 'Dagger' if 'physics.quantum' in Path(filename).read_text() else 'adjoint'
assert ours.__name__ == theirs.__name__ == wanted, (ours.__name__, theirs.__name__)
x, y = sympy_bela.symbols('x y')
X, Y = sympy.symbols('x y')
assert str(sympy_bela.adjoint(x + sympy_bela.I*y)) == str(sympy.adjoint(X + sympy.I*Y))
try:
    next(run)
except StopIteration:
    pass
else:
    raise AssertionError('fixture did not finish')
"""


@pytest.mark.parametrize("first", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("quantum", [False, True])
def test_asymmetric_quantum_imports(first, quantum, tmp_path):
    module = tmp_path / "example.py"
    module.write_text("# physics.quantum\n" if quantum else "# ordinary module\n")
    result = subprocess.run(
        [
            sys.executable,
            "-c",
            PROGRAM,
            first,
            str(module),
            str(ROOT / "tests/py/conftest.py"),
        ],
        cwd=ROOT,
        check=False,
        env={**os.environ, "PYTHONHASHSEED": "0", "MPLBACKEND": "Agg"},
        capture_output=True,
        text=True,
        timeout=30,
    )
    assert result.returncode == 0, result.stdout + result.stderr
