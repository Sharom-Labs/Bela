"""An error while row reducing (an entry's evaluation raising, as
`assoc_legendre(x, 1, 1)` at a value of `x`) propagates out of rref, rank,
nullspace and the Jordan form instead of panicking (differential fuzzer)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "Matrix(2, 2, [0, 1, x, assoc_legendre(x, 1, 1)]).jordan_form()",
    "Matrix(3, 3, [x, 0, 0, 0, 1, 0, x, 0, assoc_legendre(x, 1, 1)]).eigenvects()",
    "Matrix(2, 2, [0, 1, x, assoc_legendre(x, 1, 1)]).is_diagonalizable()",
    # 1.14's suppressed zero*infinity gave an empty nullspace and IndexError.
    # #28454 propagates NaN instead; the resulting master values are below.
    "Matrix(2, 2, [0, 0, 0, oo]).exp()",
    "Matrix(2, 2, [-1, 0, 0, zoo]).jordan_form()",
    "Matrix(2, 2, [0, 5, 0, digamma(oo)]).exp()",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    adopted = {
        "Matrix(2, 2, [0, 0, 0, oo]).exp()": "MutableDenseMatrix([[nan, nan], [nan, nan]])",
        "Matrix(2, 2, [0, 5, 0, digamma(oo)]).exp()": "MutableDenseMatrix([[nan, nan], [nan, nan]])",
        "Matrix(2, 2, [-1, 0, 0, zoo]).jordan_form()": (
            "(MutableDenseMatrix([[Integer(1), nan], [Integer(0), Integer(1)]]), "
            "MutableDenseMatrix([[Integer(-1), Integer(0)], [Integer(0), zoo]]))"
        ),
    }
    if src in adopted:
        assert expected == "ERR IndexError"
        expected = adopted[src]
    assert run(sympy_bela, src) == expected
