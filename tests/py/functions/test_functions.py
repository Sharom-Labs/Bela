"""User-defined functions: Function("f") and Function subclasses."""

import pytest
import sympy
import sympy_bela as _extensions
import sympy_bela._engine
import sympy_bela._interop
import sympy_bela.sympy as s
from sympy_bela.sympy.core.function import AppliedUndef, UndefinedFunction


@pytest.fixture
def xy():
    return s.symbols("x y")


def test_undefined_function(xy):
    x, y = xy
    f = s.Function("f")
    assert f is s.Function("f") and f is not s.Function("f", real=True)
    assert isinstance(f, UndefinedFunction) and repr(f) == "f"
    e = f(x, y)
    assert (
        isinstance(e, f) and isinstance(e, AppliedUndef) and isinstance(e, s.Function)
    )
    assert e.func is f and e.args == (x, y) and e.func(*e.args) == e
    assert str(e) == "f(x, y)" and s.srepr(f(x)) == "Function('f')(Symbol('x'))"
    assert f(x) != f(y) and f(x) == f(x)
    assert f(1).is_number is False


def test_undefined_function_assumptions(xy):
    x, _ = xy
    g = s.Function("g", real=True)
    assert g(x).is_real and g(x).is_complex and s.Function("f")(x).is_real is None


def test_ordering_matches_sympy(xy):
    x, y = xy
    f, g = s.Function("f"), s.Function("g")
    e = f(x) + g(x) + s.sin(x) + x + f(y)
    F, G = sympy.Function("f"), sympy.Function("g")
    X, Y = sympy.symbols("x y")
    E = F(X) + G(X) + sympy.sin(X) + X + F(Y)
    assert str(e) == str(E) and s.srepr(e) == sympy.srepr(E)
    assert (
        _extensions._interop.from_sympy_package(E) == e
        and _extensions._interop.to_sympy_package(e) == E
    )


class succ(s.Function):
    """n + 1 for numbers; positive."""

    is_positive = True

    @classmethod
    def eval(cls, n):
        if n.is_Number:
            return n + 1

    def _eval_is_integer(self):
        return self.args[0].is_integer

    def fdiff(self, argindex=1):
        return s.Integer(1)


def test_function_subclass(xy):
    x, _ = xy
    assert succ(2) == 3 and str(succ(x)) == "succ(x)"
    assert type(succ(x)) is succ and succ(x).func is succ
    assert succ.nargs == frozenset({1})
    assert succ(x).is_positive and succ(s.Symbol("k", integer=True)).is_integer
    assert succ(x).is_integer is None
    assert succ(x).xreplace({x: 4}) == 5  # evaluated on rebuild
    assert (succ(x) ** 2).diff(x) == 2 * succ(x)
    with pytest.raises(TypeError):
        succ(x, x)


def test_eval_errors_propagate(xy):
    x, _ = xy

    class picky(s.Function):
        @classmethod
        def eval(cls, a):
            if a == 7:
                raise ValueError("no sevens")

    with pytest.raises(ValueError, match="no sevens"):
        picky(7)
    with pytest.raises(ValueError, match="no sevens"):
        picky(x).subs(x, 7)


def test_derivatives(xy):
    x, y = xy
    f = s.Function("f")
    assert str(f(x).diff(x)) == "Derivative(f(x), x)"
    assert str(f(x**2).diff(x)) == "2*x*Subs(Derivative(f(_xi_1), _xi_1), _xi_1, x**2)"
    assert f(x).fdiff() == s.Derivative(f(x), x)
    d = s.Derivative(f(x), x)
    assert d.expr == f(x) and d.variables == (x,) and d.variable_count == ((x, 1),)
    assert s.Derivative(x**3, x).doit() == 3 * x**2
    assert d.subs(x, 1) == s.Subs(d, x, 1)
    assert s.Subs(x**2 + y, x, 3).doit() == 9 + y


def test_no_code_generation(xy):
    x, _ = xy
    with pytest.raises(NotImplementedError):
        _extensions._engine.Program([x], [s.Function("f")(x)])
