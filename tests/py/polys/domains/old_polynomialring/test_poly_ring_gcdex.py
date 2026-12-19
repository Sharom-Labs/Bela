"""``K.gcdex`` and ``K.gens`` of polynomial rings, and the normal forms over
them, against SymPy's."""

import importlib

import pytest
from compat_imports import import_compat

CASES = [
    "R.gcdex(x**2 - 1, x + 2)",
    "R.gcdex(x - 1, R(1))",
    "R.gcdex(R(-1), x)",
    "R.gcdex(R(0), R(0))",
    "R.gcdex(x**4 - 2*x**3 - 6*x**2 + 12*x + 15, x**3 + x**2 - 4*x - 4)",
    "Z.gcdex(Z.gens[0]**2 - 1, Z.gens[0] + 2)",
    "R2.gcdex(R2.gens[0], R2.gens[1])",
    "R.gens, R2.gens, F.gens, type(R.gens[0]).__name__, type(F.gens[0]).__name__",
    "R.symbols, F.symbols",
    "nf.invariant_factors(DM([[X - 1, 1, -1], [0, X, -1], [0, -1, X]], QQ[X]))",
    "nf.smith_normal_form(DM([[X - 1, 1, -1], [0, X, -1], [0, -1, X]], QQ[X])).to_Matrix()",
    "nf.smith_normal_form(DM([[1]], ZZ[X]))",
    "nf.smith_normal_form(DM([[1]], QQ[X, Y]))",
]


def run(name, src):
    M = import_compat(name)
    nf = importlib.import_module(name + ".polys.matrices.normalforms")
    DM = importlib.import_module(name + ".polys.matrices").DM
    X, Y = M.symbols("x y")
    R, F = M.QQ[X], M.QQ.frac_field(X, Y)
    ns = {
        "R": R, "Z": M.ZZ[X], "R2": M.QQ[X, Y], "F": F, "x": R.gens[0], "X": X, "Y": Y,
        "QQ": M.QQ, "ZZ": M.ZZ, "nf": nf, "DM": DM,
    }  # fmt: skip
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", isinstance(e, ValueError), type(e).__name__)
    return str(r)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run("sympy_bela", src) == run("sympy", src)
