"""SV1: live-SymPy cases for the existing inequality helper API.

The new slim_sv1_* wire operations have no same-named SymPy callable;
those use direct Python/C parity tests in tests/py and tests/c/slim_sv1.c.
"""
from _native_case_types import E

CASES = [
    ("_solve_inequality", [E(ie), E("x")], {"linear": linear})
    for ie in ["2*x-1 < 0", "Eq(2*x-1,x)", "x**2-4 < 0", "x*y <= 1"]
    for linear in [False, True]
]
