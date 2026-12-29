"""Objects of the real SymPy are rebuilt on bela, whichever class they have,
so that no SymPy object ends up inside a bela expression."""

import pytest
import sympy
import sympy_bela.sympy as sp

x, y = sp.symbols("x y")
X = sympy.Symbol("x")
F = sympy.Function("f")
f = sp.Function("f")


def ours(e):
    assert isinstance(e, sp.Basic)
    assert not any(isinstance(a, sympy.Basic) for a in sp.preorder_traversal(e))
    return e


def test_undefined_function():
    assert ours(sp.sympify(F(X))) == f(x)
    assert ours(sp.sympify(F(X) + sympy.sin(F(2)))) == f(x) + sp.sin(f(2))
    assert ours(sp.Add(x, F(X))) == x + f(x)
    assert ours(sp.diff(F(X), x)) == f(x).diff(x)
    assert ours(sp.gcd_terms(F(X))) == f(x)
    assert ours(sp.refine(F(X))) == f(x)


def test_function_classes():
    assert sp.sympify(F) is f
    assert sp.sympify(sympy.sin) is sp.sin
    assert sp.sympify(sympy.Function("g", real=True))(x).is_real is True


@pytest.mark.parametrize(
    "theirs", [X, X + 1, F(X), sympy.Integer(2), sympy.Matrix([X, 1])]
)
def test_conversion_to_real_sympy(theirs):
    class Foreign:
        def _sympy_(self):
            return theirs

    assert sp.sympify(Foreign()) == sp.sympify(theirs)
    ours(sp.sympify(Foreign()))


def test_users_class_is_refused():
    class sin(sympy.Function):
        pass

    with pytest.raises(NotImplementedError, match="cannot convert sin"):
        sp.sympify(sin(X))
