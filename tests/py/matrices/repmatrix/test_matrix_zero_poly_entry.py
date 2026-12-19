"""A matrix keeps only its entries `!= 0` (SymPy's
`_flat_list_to_DomainMatrix`), so a zero Poly entry, which equals 0,
becomes Integer(0); a Float zero (not equal to 0) stays (differential
fuzzer)."""

import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "Matrix([[Poly(0, x), x]])",
    "Matrix([[Poly(x + 1, x), x]])",
    "Matrix([[Poly(0, x, y), 1]])",
    "Matrix([[PurePoly(0, x), 1]])",
    "ImmutableMatrix([[Poly(0, x), x]])",
    "Matrix(1, 2, [Poly(0, x), x])",
    "Matrix([[Poly(2, x)]])",
    "SparseMatrix([[Poly(0, x), x]])",
    "Matrix([[Poly(0, x), x]]).T",
    "Matrix([[Poly(0, x), x]]) + Matrix([[1, 1]])",
    "Matrix([[Float(0), 1]])",
    "Matrix([[S.false, 1]])",
    "Matrix(2, 2, lambda i, j: Poly(i*j, x))",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"))
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
