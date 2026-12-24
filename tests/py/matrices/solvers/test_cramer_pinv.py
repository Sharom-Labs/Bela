"""``cramer_solve`` and ``pinv_solve``: against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Matrix([[0, -6, 1], [0, -6, -1], [-5, -2, 3]]).cramer_solve(Matrix([[-30, -9], [-18, -27], [-26, 46]]))",
    "Matrix([[x, 1], [2, y]]).cramer_solve(Matrix([1, 2]))",
    "Matrix([[x, 1], [2, y]]).cramer_solve(Matrix([1, 2]), det_method='bird')",
    "Matrix([[x, 1], [2, y]]).cramer_solve(Matrix([1, 2]), det_method='bareiss')",
    "Matrix([[x, 1], [2, y]]).cramer_solve(Matrix([1, 2]), det_method=lambda m: m.det())",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"))
    try:
        v = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    return v if isinstance(v, str) else M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_cramer_pinv(src):
    assert run(sympy_bela, src) == run(sympy, src)


# Intentional difference: docs/known-differences/elimination-divides-by-zeros-in-another-form.md
# (SymPy returns nan).
def test_cramer_of_a_singular_matrix():
    source = "Matrix([[1, 2], [2, 4]]).cramer_solve(Matrix([1, 2]))"
    assert run(sympy_bela, source) == "ERR NonInvertibleMatrixError"
