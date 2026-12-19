"""Keep stable errors for invalid NaN spectral data after EX inference.

The old formal-domain and #30344-only outcomes are retained as evidence;
EX fallback must not manufacture a NaN eigenbasis. See the scoped decision
in docs/notes/matrix-nonfinite-compatibility.md.
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from nan_sort_adoptions import MATRIX_EXPECTATIONS
from reference_outcome import expected_outcome

CASES = [
    "Matrix([[0, 2], [sin(nan), 0]]).eigenvects()",
    "Matrix([[0, Abs(nan)], [2, e + x]]).eigenvects()",
    "Matrix([[-1, 1], [nan**m, 0]]).diagonalize()",
    "Matrix(2, 2, [0, Piecewise((1, p < -1), (z, True)), x, nan**2]).eigenvects()",
    "Matrix([[1, nan], [nan, 0]]).eigenvects()",
    "Matrix([[1, nan], [nan, 0]]).is_diagonalizable()",
    "Matrix([[nan, 0], [0, 1]]).eigenvects()",
    "Matrix([[0, 2], [nan, 0]]).jordan_form()",
    "CRootOf(x**2 + nan, 0)",
    "CRootOf(x**2 + oo, 0)",
]


def run(M, src):
    ns = public(M)
    ns.update({s: M.Symbol(s) for s in "xzpem"})
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    if src in MATRIX_EXPECTATIONS:  # Master #30344, original input retained.
        assert expected == "ERR TypeError"
        expected = MATRIX_EXPECTATIONS[src]
        # Retain the exact earlier #30344-only outcome, but reject its
        # invalid-data eigenbasis: even e1 has a NaN residual. This is NOT
        # adoption of master's different (also invalid) EX-fallback basis.
        assert expected == (
            "[(nan, 1, [MutableDenseMatrix([[Integer(1)], [Integer(0)]])]), "
            "(Integer(1), 1, [MutableDenseMatrix([[Integer(0)], [Integer(1)]])])]"
        )
        expected = "ERR PolynomialError"
    assert run(sympy_bela, src) == expected
