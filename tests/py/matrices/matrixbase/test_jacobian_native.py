"""MatrixBase.jacobian computed by the engine (a column of entries at a
time, sharing work), compared with live SymPy: results, result classes and
errors, including undefined-function and derivative variables."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "Matrix([x**2*y, x*sin(y)]).jacobian(Matrix([x, y]))",
    "Matrix([[x**2*y, x*sin(y)]]).jacobian([x, y])",
    "Matrix([x*y]).jacobian((x, y))",
    "Matrix([[x, y]]).jacobian(Matrix([[x, y]]))",
    "ImmutableMatrix([x*y, y]).jacobian([x, y])",
    "SparseMatrix([x*y, 0, y]).jacobian([y])",
    "ImmutableSparseMatrix([x*y, 0]).jacobian(Matrix([x]))",
    "Matrix([x, y]).jacobian(MatrixSymbol('X', 2, 1))",
    "Matrix([X[0, 0]**2, X[1, 0]*x]).jacobian(MatrixSymbol('X', 2, 1))",
    "Matrix(0, 1, []).jacobian([x, y])",
    "Matrix([x, y]).jacobian(Matrix(0, 1, []))",
    "Matrix([[x, y], [y, x]]).jacobian([x])",
    "Matrix([x, y]).jacobian(Matrix([[x, y], [y, x]]))",
    "Matrix([x]).jacobian(x)",
    "Matrix([x, y]).jacobian([2*x])",
    "Matrix([x, y]).jacobian([x, 1])",
    "Matrix([sin(q(t))*u(t), cos(q(t))*q(t).diff(t)]).jacobian([q(t), u(t)])",
    "Matrix([sin(q(t))*u(t)**2, q(t).diff(t)**2]).jacobian([q(t).diff(t), u(t)])",
    "Matrix([f(q(t)), f(q(t), t), q(t)*f(t)]).jacobian([q(t)])",
    "Matrix([f(q(t)).diff(t), Derivative(q(t)**2, t), q(t).diff(t, 2)]).jacobian([q(t)])",
    "Matrix([Subs(f(x, q(t)), x, q(t)), Integral(q(t)*x, (x, 0, q(t)))]).jacobian([q(t)])",
    "Matrix([q(t), q(t)**2, exp(q(t))]).jacobian([q(t), t])",
    "Matrix([g(), g()*x]).jacobian([g(), x])",
    "Matrix([x > 1, x]).jacobian([x])",
    "Matrix([Sum(x**k, (k, 0, y)), Piecewise((x, x > 0), (y, True))]).jacobian([x, y])",
    "Matrix([(sin(q(t)) + cos(q(t)))**2*u(t), (sin(q(t)) + cos(q(t)))**3]).jacobian([q(t)])",
    "Matrix([x, y]).jacobian([Tuple(x, y)])",
    "Matrix([x, y]).jacobian([x + y])",
]


def run(M, src):
    ns = public(M)
    t, x, y, k = M.symbols("t x y k")
    ns.update(
        t=t,
        x=x,
        y=y,
        k=k,
        q=M.Function("q"),
        u=M.Function("u"),
        f=M.Function("f"),
        g=M.Function("g"),
        X=M.MatrixSymbol("X", 2, 1),
    )
    try:
        r = eval(src, ns)
        return f"{type(r).__name__} {M.srepr(r)}"
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
