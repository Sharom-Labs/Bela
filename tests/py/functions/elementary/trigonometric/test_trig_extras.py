"""Trigonometric and hyperbolic extras against SymPy: the besselj and sinc
rewrites, ``period``, ``sec``/``csc`` ``taylor_term``, the bounds at
``zoo`` and ``is_zero`` of unevaluated multiples of ``pi``."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    # _eval_rewrite_as_besselj
    "cos(2*x + 1).rewrite(besselj)",
    "sin(p).rewrite(besselj)",
    "sinh(x).rewrite(besselj)",
    # sinc
    "sin(x).rewrite(sinc)",
    "sin(2*x + y).rewrite(sinc)",
    "sinc(x**2).rewrite(jn)",
    "sinc(n*pi, evaluate=False).is_zero",
    "sinc(2*pi, evaluate=False).is_zero",
    "sinc(i*pi, evaluate=False).is_zero",
    "sin(n*pi, evaluate=False).is_zero",
    "cos(n*pi, evaluate=False).is_zero",
    "cot(n*pi + pi/2, evaluate=False).is_zero",
    # period
    "sin(x**2).period(x)",
    "sec(x**2).period(x)",
    "cos(pi*(x/4 + Rational(1, 4))).period()",
    "sin(1).period()",
    # taylor_term
    "[sec(x).taylor_term(k, x) for k in range(-1, 9)]",
    "[csc(x).taylor_term(k, x) for k in range(-1, 9)]",
    # zoo
    "atan(zoo)",
    # hyperbolic is_zero
    "sinh(2*pi*I, evaluate=False).is_zero",
    "sinh(pi*I, evaluate=False).is_zero",
    "sinh(pi*I/2, evaluate=False).is_zero",
    "sinh(x + 2*pi*I, evaluate=False).is_zero",
    "cosh(5*I*pi/2, evaluate=False).is_zero",
    "cosh(I*pi/2, evaluate=False).is_zero",
    "cosh(2*pi*I, evaluate=False).is_zero",
    "cosh(x, evaluate=False).is_zero",
]


def run(M, c):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        z=M.Symbol("z"),
        p=M.Symbol("p", positive=True),
        n=M.Symbol("n", integer=True, nonzero=True),
        i=M.Symbol("i", integer=True),
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, list):
        return repr([M.srepr(a) for a in v])
    if isinstance(v, (bool, type(None))):
        return repr(v)
    return M.srepr(v) + " | " + str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    # #28361: preserve the original input, adopt master's symbolic result.
    expected = "atan(zoo) | atan(zoo)" if src == "atan(zoo)" else run(sympy, src)
    assert run(sympy_bela, src) == expected


@pytest.mark.parametrize("name", ["csc", "sec"])
def test_declared_reciprocal_fdiff(name):
    import importlib

    def run(lib):
        owner = importlib.import_module(
            f"{lib.__name__}.functions.elementary.trigonometric"
        ).ReciprocalTrigonometricFunction
        return str(owner.fdiff(getattr(lib, name)(lib.Symbol("x"))))

    assert run(sympy_bela) == run(sympy)


def test_cot_period_selects_the_default_variable_from_the_public_symbol_set():
    x, y = sympy_bela.symbols("x y")
    arg = 3 * x + y
    expr = sympy_bela.cot(arg)
    assert expr.period(x) == sympy_bela.pi / 3
    assert expr.period(y) == sympy_bela.pi
    assert expr.period() == {x: sympy_bela.pi / 3, y: sympy_bela.pi}[next(iter(arg.free_symbols))]


def test_sine_of_a_rational_symbol_that_may_be_zero():
    q = sympy_bela.Symbol("q", rational=True)
    value = sympy_bela.sin(q)
    assert value.is_rational is None
    assert value.is_irrational is None
    assert value.subs(q, 0) == 0
    assert value.subs(q, 1).is_irrational is True
