"""symengine and bela in SymPy's place convert each other's objects."""

import subprocess
import sys

import pytest

pytest.importorskip("symengine")

PROGRAM = """
import sympy_bela.auto
import symengine
import sympy
r, x = symengine.Symbol("r"), sympy.Symbol("r")
assert not hasattr(x, "_sympy_")
assert symengine.sympify(x + 1) == r + 1
assert r == x and x == r
assert r * x == r**2 and x * r == x**2
assert sympy.integrate(symengine.exp(-3*r)*r**2, (r, 0, sympy.oo)) == sympy.Rational(2, 27)
assert symengine.sympify(sympy.Matrix([[x, 1]])) == symengine.Matrix([[r, 1]])
"""


def test_mixed_expressions_and_matrices():
    subprocess.run([sys.executable, "-c", PROGRAM], check=True, timeout=60)
