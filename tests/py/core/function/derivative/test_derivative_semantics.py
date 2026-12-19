"""``Derivative``, ``Subs`` and function-class semantics that used to give
silently wrong results: ``_diff_wrt`` and ``is_Derivative``, the attributes
of ``Function('f')`` itself, ``Subs.doit`` of a derivative that is zero
before substitution, substituting a subderivative, ``exp`` substitution
of ``E`` by a function, ``ArgumentIndexError`` from a user ``fdiff``, and
``is_scalar = False`` classes: against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "f._diff_wrt",
    "f(x)._diff_wrt",
    "Derivative(f(x), x).is_Derivative",
    "x.is_Derivative",
    "f.free_symbols",
    "f.is_number",
    "f(1).is_number",
    "sin.free_symbols",
    "Subs(Derivative(f(y), x, y), y, g(x)).doit()",
    "Subs(Derivative(f(y), y), y, g(x)).doit()",
    "Subs(Derivative(f(x, y), x, y), y, x**2).doit()",
    "Subs(Derivative(x*y, x), y, 2).doit()",
    "Derivative(Derivative(exp(x), x), x).subs(Derivative(exp(x), x), exp(x))",
    "Derivative(exp(x), x).subs(exp(x), Derivative(exp(x), x))",
    "Derivative(f(x), (x, 3)).subs(Derivative(f(x), x), g(x))",
    "Derivative(f(x, y), x, (y, 2)).subs(Derivative(f(x, y), y), g(x, y))",
    "Derivative(f(x, y), x, y).subs(Derivative(f(x, y), x, y), z)",
    "(E*E).subs(E, E*E)",
    "exp(2).subs(E, exp(2))",
    "exp(x).subs(E, sin(y))",
    "E.subs(E, sin(y))",
    "sin(x, x)",
    "atan2(x)",
    "Function('h', nargs=2)(x)",
    "Function('h', nargs=(1, 2))(x, x, x)",
]


def run(M, src):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        z=M.Symbol("z"),
        f=M.Function("f"),
        g=M.Function("g"),
    )
    try:
        v = eval(src, ns)
        if isinstance(v, (bool, type(None), set)):
            return repr(v)
        return M.srepr(v)
    except TypeError as e:
        return f"ERR TypeError {e}"
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_derivative_semantics(src):
    assert run(sympy_bela, src) == run(sympy, src)


def user_classes(M):
    from importlib import import_module

    ArgumentIndexError = import_module(M.__name__ + ".core.function").ArgumentIndexError

    class myfunc(M.Function):
        nargs = 1

        def fdiff(self, idx):
            raise ArgumentIndexError

    return myfunc


@pytest.mark.parametrize("M", [sympy_bela, sympy])
def test_user_classes(M):
    myfunc = user_classes(M)
    x = M.Symbol("x")
    # an ArgumentIndexError from fdiff gives the default derivative
    assert myfunc(x).diff(x) == M.Derivative(myfunc(x), x)
    with pytest.raises(TypeError, match="takes exactly 1 argument"):
        myfunc(x, x)


@pytest.mark.parametrize("lib", [sympy_bela, sympy])
def test_finite_difference_and_shallow_doit(lib):
    x = lib.Symbol("x")
    d = lib.Derivative(x**3, x, evaluate=False)
    assert str(d.as_finite_difference()) == "-(x - 1/2)**3 + (x + 1/2)**3"
    assert d.doit(deep=False) == 3 * x**2
    u = lib.UnevaluatedExpr(x + 1)
    assert u.doit(deep=False) == x + 1
