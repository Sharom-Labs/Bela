"""`singular_values` diagonalizes `M.H*M` with `M.H` the entries' `adjoint()`,
which can stay unevaluated (`adjoint(x**(-1/2))`) where `conjugate` would
not (differential fuzzer)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "Matrix(3, 3, [2, 0, -r, c*x/2, 0, 6, x**Rational(-1, 2), 0, Rational(3, 4)]).singular_values()",
    "Matrix([[x**Rational(-1, 2), 1], [0, 2]]).singular_values()",
    "Matrix([[x**Rational(-1, 2), 1, 3]]).singular_values()",
    "Matrix([[x**Rational(-1, 2), 1], [0, 2]]).condition_number()",
    "Matrix([[sqrt(x), I], [0, 2]]).singular_values()",
]


def run(M, src):
    ns = public(M)
    ns.update({s: M.Symbol(s) for s in "xrc"})
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
