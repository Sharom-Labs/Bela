"""Eigenvectors over Gaussian or algebraic polynomial and rational function
domains (`ZZ_I(z)`, `ZZ_I(sqrt(x))`, `QQ<sqrt(2)>(z)`): SymPy's
`_eigenvects_DOM` factors the characteristic polynomial there and computes
the null spaces over the extension fields (differential fuzzer)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "Matrix(2, 2, [0, I/z, 1, 0]).diagonalize()",
    "Matrix(2, 2, [3, x**Rational(3, 2), 3, I - 1]).eigenvects()",
    "Matrix(2, 2, [I, -1, -p, e/2]).diagonalize()",
    "Matrix(2, 2, [y, n*I, 1, sinh(Rational(1, 3))]).eigenvects()",
    "Matrix(2, 2, [3, Si(I), 2, 5]).is_diagonalizable()",
    "Matrix(2, 2, [k, 2, log(I), 3]).eigenvects()",
    "Matrix(2, 2, [cosh(x), 1, log(I), y]).eigenvects()",
    "Matrix(3, 3, [0, 0, 2, 2, 0, Float('-2.5', 5)**Rational(1, 2), 2, 3, sqrt(x)]).eigenvects()",
    "Matrix([[I*z, 1], [0, z]]).eigenvects()",
    "Matrix([[I*z, 1, 0], [0, I*z, 0], [0, 0, z]]).jordan_form()",
    "Matrix([[I*z, 1], [0, I*z]]).is_diagonalizable()",
    "Matrix([[I, z], [z, -I]]).eigenvects()",
    "Matrix([[sqrt(2)*z, I], [I, z]]).eigenvects()",
    "Matrix([[x, I], [I*y, x]]).diagonalize()",
    "Matrix([[2*I, 0, z], [0, 2*I, 0], [0, 0, 1/z]]).eigenvects()",
    "Matrix([[z, I], [-I, z]]).jordan_form()",
    "Matrix([[x**Rational(3, 2), 1], [I, 2]]).jordan_form()",
]


def run(M, src):
    ns = public(M)
    ns.update({s: M.Symbol(s) for s in "xyzpne"})
    ns.update(k=M.Symbol("k"))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
