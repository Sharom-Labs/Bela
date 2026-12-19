"""Assigning ``Dummy._count`` sets the numbering of later Dummies, as in
SymPy (checked through linodesolve's renumbered integration constants)."""

import os
import subprocess
import sys

# SymPy 1.14.0's answer for DUMMY_COUNT_CODE (PYTHONHASHSEED=0), stored.
DUMMY_COUNT_SYMPY = (
    "[C1*t + C1 + C2 - 10*t**3 + 10*t**2 + t*(15*t**2 - 5*t) - 10*t, "
    "C1*t + C2 - 10*t**3 - 5*t**2 + t*(15*t**2 - 5*t) - 5*t] "
    "[Add(Mul(Symbol('C1'), Symbol('t')), Symbol('C1'), Symbol('C2'), "
    "Mul(Integer(-1), Integer(10), Pow(Symbol('t'), Integer(3))), "
    "Mul(Integer(10), Pow(Symbol('t'), Integer(2))), "
    "Mul(Symbol('t'), Add(Mul(Integer(15), Pow(Symbol('t'), Integer(2))), "
    "Mul(Integer(-1), Integer(5), Symbol('t')))), "
    "Mul(Integer(-1), Integer(10), Symbol('t'))), "
    "Add(Mul(Symbol('C1'), Symbol('t')), Symbol('C2'), "
    "Mul(Integer(-1), Integer(10), Pow(Symbol('t'), Integer(3))), "
    "Mul(Integer(-1), Integer(5), Pow(Symbol('t'), Integer(2))), "
    "Mul(Symbol('t'), Add(Mul(Integer(15), Pow(Symbol('t'), Integer(2))), "
    "Mul(Integer(-1), Integer(5), Symbol('t')))), "
    "Mul(Integer(-1), Integer(5), Symbol('t')))]\n"
)

DUMMY_COUNT_CODE = """
import sys
from importlib import import_module
S = import_module(sys.argv[1])
ode = import_module(sys.argv[1] + ".solvers.ode.ode")
systems = import_module(sys.argv[1] + ".solvers.ode.systems")
t = S.Symbol("t")
S.Dummy._count = 99
r = ode.constant_renumber(systems.linodesolve(
    S.Matrix([[1, -1], [1, -1]]), t, b=S.Matrix([15*t - 10, -15*t - 5]),
    type="type2", doit=True), variables=[t])
print(r, S.srepr(r))
"""


def test_dummy_count_assignment_numbers_following_dummies():
    # As SymPy's ``Dummy._count = n``; at 99 the constants renumber as
    # SymPy's do there (C1 and C2 swapped).
    env = dict(os.environ, PYTHONHASHSEED="0")
    out = subprocess.run(
        [sys.executable, "-c", DUMMY_COUNT_CODE, "sympy_bela.sympy"],
        capture_output=True,
        text=True,
        env=env,
        check=True,
        timeout=600,
    ).stdout
    assert out == DUMMY_COUNT_SYMPY
