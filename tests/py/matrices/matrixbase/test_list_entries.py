"""SymPy's deprecated non-``Expr`` matrix entries: a Python list (its
items sympified) or a matrix of a block form built with ``evaluate=False``
stays itself, and a non-``Expr`` ``Basic`` set by ``__setitem__`` is stored
as SymPy's EXRAW domain stores it, all with the deprecation warning
(``matrices/tests/test_matrices.py::test_creation``)."""

import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "Matrix([[[1], (2,)]])",
    "Matrix([[[1], (2,)]]).tolist()",
    "Matrix([[[1], (2,)]]).T.tolist()",
    "type(Matrix([[[1], (2,)]])[0, 0]).__name__",
    "type(Matrix([[[1], (2,)]])[0, 0][0]).__name__",
    "type(Matrix([[[1], (2,)]])[0, 1]).__name__",
    "Matrix([[[x, [2]]]]).tolist()",
    "Matrix([[[1], (2,)]]).shape",
    "Matrix([[[1], (2,)]]) == Matrix([[[1], (2,)]])",
    "Matrix([ones(2), MatrixSymbol('A', 2, 2)], evaluate=False)",
    "Matrix([ones(2), MatrixSymbol('A', 2, 2)], evaluate=False).tolist()",
    "type(Matrix([ones(2), MatrixSymbol('A', 2, 2)], evaluate=False)[0, 0]).__name__",
    "(lambda o: Matrix([o, MatrixSymbol('A', 2, 2)], evaluate=False)[0, 0] is o)(ones(2))",
    "(lambda m: m[0, 0] is m[0, 0])(Matrix([[[1], (2,)]]))",
    "setitem(Matrix([[0]]), S.EmptySet)",
    "setitem(Matrix([[1, 2]]), S.EmptySet)",
    "setitem(Matrix([[1, 2]]), FiniteSet(1))",
    "setitem(Matrix([[1, 2]]), 'a')",
]


def setitem(M, value):
    M[0, 0] = value
    return M


def run(M, src):
    ns = {k: getattr(M, k) for k in dir(M) if not k.startswith("_")}
    ns.update(x=M.Symbol("x"), setitem=setitem)
    with warnings.catch_warnings(record=True) as w:
        warnings.simplefilter("always")
        try:
            r = str(eval(src, ns))
        except Exception as e:  # noqa: BLE001 - compare the error
            r = f"ERR {type(e).__name__}: {e}"
    return r, sorted({type(i.message).__name__ for i in w})


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
