"""`eigenvects` of a numeric matrix with Floats goes to `mpmath.eig` before
any shape check, so a non-square one gets mpmath's outcome (one row: the
first entry with `[1.0]`; tall: IndexError; wide: ValueError); and
mpmath's matrix takes each Float's `_mpf_` with all its bits, which decides
when the precision loop stops (differential fuzzer). The NonSquareMatrixError
message of `eigenvals` shows `str(M)` on one line."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "Matrix(2, 1, [0, Float('-2.5')]).eigenvects()",
    "Matrix(1, 2, [0, Float('-2.5')]).eigenvects()",
    "Matrix(1, 3, [Float('1.5'), 2, 3]).eigenvects()",
    "Matrix(2, 3, [Float('1.5'), 2, 3, 4, 5, 6]).eigenvects()",
    "Matrix(3, 2, [Float('1.5'), 2, 3, 4, 5, 6]).eigenvects()",
    "Matrix(2, 3, [Float('1.5'), 2, 3, 4, 5, x]).eigenvects()",
    "Matrix(1, 2, [sqrt(2)*Float('1.5'), 1]).eigenvects()",
    "Matrix(2, 1, [0, Float('-2.5')]).diagonalize()",
    "Matrix(1, 2, [0, Float('-2.5')]).left_eigenvects()",
    "Matrix(2, 2, [Float('-2.5'), 0, Integer(3)**-2, 3]).eigenvects()",
    "Matrix(2, 2, [Float('-2.5'), 0, Integer(3)**-2, 3]).eigenvals()",
    "Matrix(3, 3, [Float('0.1'), Rational(1, 3), 0, 1, Rational(2, 7), 3, 5, Rational(1, 11), 1]).eigenvects()",
    "Matrix(2, 2, [Float('0.1', 30), Rational(1, 3), 0, Rational(2, 7)]).eigenvects()",
    "Matrix(2, 3, [Float('1.5'), 2, 3, 4, 5, 6]).eigenvals()",
    "Matrix(2, 3, [Rational(1, 2), 2, 3, 4, 5, x]).eigenvals()",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error and message
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
