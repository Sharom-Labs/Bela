"""det_perm, det_minor, det_quick and inv_quick, compared with SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def run(m, case):
    ss = importlib.import_module(m.__name__ + ".solvers.solvers")
    ns = {
        k: getattr(ss, k) for k in ("det_perm", "det_minor", "det_quick", "inv_quick")
    }
    ns.update(Matrix=m.Matrix, symbols=m.symbols, x=m.Symbol("x"))
    try:
        v = eval(case, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"
    if isinstance(v, m.MatrixBase):
        return [m.srepr(e) for e in v]
    return m.srepr(v)


CASES = [
    "det_perm(Matrix(4, 4, symbols('a:16')))",
    "det_minor(Matrix(4, 4, symbols('a:16')))",
    "det_quick(Matrix(3, 3, [1, *symbols('a:8')]))",
    "det_quick(Matrix(3, 3, list(range(9))))",
    "inv_quick(Matrix(3, 3, symbols('a:9')))",
    "inv_quick(Matrix(3, 3, [1, *symbols('a:8')]))",
    "inv_quick(Matrix(2, 2, [x, x, x, x]))",
]


@pytest.mark.parametrize("case", CASES)
def test_matches_sympy(case):
    assert run(sympy_bela, case) == run(sympy, case)
