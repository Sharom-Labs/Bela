"""Function classes (``f = Function('f')``, ``cos``) as arguments: SymPy's
non-strict ``sympify`` keeps a class as it is, so a ``Tuple`` or a ``Subs``
holds it, prints it and gives it back, and ``Subs.doit`` substitutes it
(``core/tests/test_function.py::test_subs_in_derivative``)."""

import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.functions.combinatorial import numbers

CASES = [
    "Subs(Derivative(f(f(x)), x), f, cos)",
    "srepr(Subs(Derivative(f(f(x)), x), f, cos))",
    "latex(Subs(Derivative(f(f(x)), x), f, cos))",
    "pretty(Subs(Derivative(f(f(x)), x), f, cos))",
    "Subs(Derivative(f(f(x)), x), f, cos).args",
    "Subs(Derivative(f(f(x)), x), f, cos).variables[0] is f",
    "Subs(Derivative(f(f(x)), x), f, cos).point[0] is cos",
    "Subs(Derivative(f(f(x)), x), f, cos).free_symbols",
    "Subs(Derivative(f(x, y), x), (f, y), (g, 2)).doit()",
    "Subs(f(x), f, cos).doit()",
    "Subs(f(x) + x, (f, x), (cos, 2)).doit()",
    "Subs(f(x), f, g).doit()",
    "Subs(f(x), f, cos).subs(x, 2)",
    "Derivative(f(f(x)), x).subs(f, cos)",
    "Tuple(f, cos, 1)",
    "srepr(Tuple(f, cos, 1))",
    "Tuple(f, cos)[0] is f",
    "Tuple(f, x).subs(x, 2)",
    "Tuple(f, cos) == Tuple(f, cos)",
    "Tuple(f) == Tuple(g)",
    "Tuple(f, x).subs(f, cos)",
    "Subs(f(x), f, cos).subs(f, g)",
    "Tuple(f, x).xreplace({x: 2})",
]


def run(M, src):
    ns = {k: getattr(M, k) for k in dir(M) if not k.startswith("_")}
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"), f=M.Function("f"), g=M.Function("g"))
    try:
        return str(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


# nargs of Function subclasses from their eval signature.
def test_positional_kinds_and_optional_counts():
    def evaluate(cls, x, /, y=0, *, flag=False):
        return None

    class F(sympy_bela.Function):
        eval = classmethod(evaluate)

    assert tuple(F._nargs) == (1, 2)
    from sympy_bela.sympy.core.function import arity

    assert arity(F) == (0, 1)


def test_variadic_preserves_inherited_nargs():
    class Parent(sympy_bela.Function):
        nargs = 2

    class Child(Parent):
        @classmethod
        def eval(cls, *args):
            return None

    assert tuple(Child._nargs) == (2,)


def test_signature_lookup_failure_keeps_class_fallback():
    def evaluate(cls, x):
        return None

    evaluate.__signature__ = "invalid signature"

    class Parent(sympy_bela.Function):
        nargs = 3

    class F(Parent):
        eval = classmethod(evaluate)

    assert tuple(F._nargs) == (3,)


# The base Function.fdiff method and custom overrides.
def test_base_fdiff_does_not_dispatch_builtin_override():
    x = sympy_bela.Symbol("x")
    assert sympy_bela.Function.fdiff(sympy_bela.sin(x)) == sympy_bela.Derivative(
        sympy_bela.sin(x), x, evaluate=False
    )
    assert sympy_bela.sin(x).fdiff() == sympy_bela.cos(x)
    assert (
        str(sympy_bela.Function.fdiff(sympy_bela.exp(x**2)))
        == "Subs(Derivative(exp(_xi_1), _xi_1), _xi_1, x**2)"
    )


def test_base_fdiff_keeps_custom_override_for_actual_differentiation():
    class Custom(sympy_bela.Function):
        def fdiff(self, argindex=1):
            return sympy_bela.Integer(7)

    x = sympy_bela.Symbol("x")
    v = Custom(x)
    assert sympy_bela.Function.fdiff(v) == sympy_bela.Derivative(v, x, evaluate=False)
    assert v.diff(x) == 7


def test_base_fdiff_index_protocol():
    class Index:
        def __ge__(self, other):
            return True

        def __le__(self, other):
            return True

        def __sub__(self, other):
            return 0

    x = sympy_bela.Symbol("x")
    v = sympy_bela.Function("f")(x)
    assert sympy_bela.Function.fdiff(v, Index()) == sympy_bela.Derivative(v, x, evaluate=False)
    with pytest.raises(TypeError, match="tuple indices must be integers or slices"):
        sympy_bela.Function.fdiff(v, 1.0)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_function_class_identity_arity_and_pickle(lib):
    f = lib.Function("co2_f", nargs=(2, 1, 2), real=True)
    assert lib.Function("co2_f", nargs=(2, 1, 2), real=True) is f
    if lib is sympy_bela:
        # Main canonicalizes cache keys; SymPy retains the requested tuple.
        assert lib.Function("co2_f", nargs=(1, 2), real=True) is f
    assert lib.Function("co2_f", nargs=(1, 2), real=False) is not f
    assert f.nargs == lib.FiniteSet(1, 2)
    x = lib.Symbol("x")
    assert f(x).func is f
    for protocol in (0, 1):
        with pytest.raises(NotImplementedError, match="protocol 2 or higher"):
            pickle.dumps(f(x), protocol)
    for protocol in range(2, 6):
        assert pickle.loads(pickle.dumps(f(x), protocol)) == f(x)

    class UserFunction(lib.Function):
        @classmethod
        def eval(cls, x, y=1):
            return None

    assert UserFunction.nargs == lib.FiniteSet(1, 2)
    assert UserFunction(x).func is UserFunction
    assert type(UserFunction(x)) is UserFunction


def test_number_theory_functions_know_how_many_arguments_they_take():
    for name in ("legendre_symbol", "jacobi_symbol", "kronecker_symbol"):
        assert getattr(sympy_bela, name).nargs == sympy_bela.FiniteSet(2)
    for function in (numbers.divisor_sigma, numbers.udivisor_sigma):
        assert function.nargs == sympy_bela.FiniteSet(1, 2)
