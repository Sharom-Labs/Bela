"""``Expr.diff`` with matrix expressions goes through ``ArrayDerivative``
(SymPy's ``_derivative_dispatch``), and the free symbols of a ``Sum`` over
matrix elements include the matrix: against SymPy.

bela lacks SymPy's array-expression algorithm (``_matrix_derivative``):
the derivatives that need it stay unevaluated ``ArrayDerivative``s instead
of being computed; those are checked here never to be a (wrong) zero."""

import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "X.diff(A)",
    "x.diff(X)",
    "X.diff(x)",
    "(x*X).diff(x)",
    "diff(x*X, x)",
    "x.diff(X, x)",
    "x.diff(Matrix([x, y]))",
    "(x*y).diff(Matrix([[x, y]]))",
    "Matrix([x, y]).diff(x)",
    "Derivative(X, X).doit()",
    "Sum(w[j, 0], (j, 0, n - 1)).free_symbols",
    "diff(Sum(w[j, 0], (j, 0, n - 1)), w[p, 0])",
    "diff(Sum(w[j, 0], (j, 0, 3)), w[p, 0])",
    "diff((D*w)[k, 0], w[p, 0])",
    "diff((D*w)[k, 0], w[p, 0]).doit()",
    "(D*D)[i, k].diff(D[m, p])",
    "(D.T*D)[0, 0].diff(D[0, 0])",
    "D[i, k].diff(D[m, p])",
    # matrix-by-matrix derivatives, through array expressions
    "x2.diff(x2)",
    "(3*A).diff(A)",
    "(x2.T*y2).diff(x2)",
    "MatMul(x2.T, OneMatrix(k, 1)).diff(x2)",
    "Trace(X).diff(X)",
]


def namespace(M):
    ns = public(M)
    n, k, p, m, i, j = M.symbols("n k p m i j", integer=True)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        n=n,
        k=k,
        p=p,
        m=m,
        i=i,
        j=j,
        X=M.MatrixSymbol("X", 2, 2),
        A=M.MatrixSymbol("A", 2, 2),
        D=M.MatrixSymbol("D", n, n),
        w=M.MatrixSymbol("w", n, 1),
        x2=M.MatrixSymbol("x", k, 1),
        y2=M.MatrixSymbol("y", k, 1),
    )
    return ns


def run(M, src):
    try:
        v = eval(src, namespace(M))
        if isinstance(v, set):
            return repr(sorted(map(str, v)))
        # dummies compare by name: their indices are per process
        return re.sub(r"dummy_index=\d+", "", M.srepr(v))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_matrix_derivative_dispatch(src):
    if src == "Derivative(X, X).doit()":
        # Master #25150 routes direct constructors through ArrayDerivative.
        # 1.14's zero matrix is wrong: dX/dX is a rank-four identity tensor.
        assert run(sympy_bela, src) == (
            "PermuteDims(ArrayTensorProduct(Identity(Integer(2)), Identity(Integer(2))), "
            "Permutation(3)(1, 2))"
        )
    elif src == "(3*A).diff(A)":
        # #30132 keeps the scalar separate from the identity matrix axes.
        assert run(sympy_bela, src) == (
            "PermuteDims(ArrayTensorProduct(Integer(3), Identity(Integer(2)), "
            "Identity(Integer(2))), Permutation(3)(1, 2))"
        )
    else:
        assert run(sympy_bela, src) == run(sympy, src)
