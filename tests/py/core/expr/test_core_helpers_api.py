"""Small ``sympy.core`` helpers against SymPy's: ``weak``/``strict``,
``Eq.as_poly``, ``uniquely_named_symbol``, ``disambiguate``, the
traversal helpers, ``Derivative._sort_variable_count`` and
``expand_numer``/``expand_denom``."""

import importlib

import pytest
from compat_imports import import_compat

CASES = [
    "[r.weak for r in (Lt(x, 1), Gt(x, 1), Le(x, 1), Ge(x, 1), Eq(x, 1), Lt(1, 2))]",
    "[r.strict for r in (Lt(x, 1), Gt(x, 1), Le(x, 1), Ge(x, 1), Ne(x, 1), Le(2, 2))]",
    "Eq(x**2, y).as_poly(x)",
    "symbol.uniquely_named_symbol('x', [x, Symbol('x0'), f(y)])",
    "symbol.uniquely_named_symbol('f', f(x))",
    "symbol.uniquely_named_symbol('x9', Symbol('x9'))",
    "symbol.uniquely_named_symbol(('y', Symbol('y', positive=True)), x)",
    "symbol.disambiguate(Dummy('x'), x, Symbol('x', integer=True), Dummy('y')*y)",
    "symbol.disambiguate(Dummy('x_1'), Dummy('x_1'), Symbol('_x'))",
    "list(traversal.iterargs(Integral(f(x), (x, 0, y))))",
    "list(traversal.iterfreeargs(Integral(f(x), (x, 0, y))))",
    "list(traversal.walk(Max(x, Min(y, Max(1, z))), Max, Min))",
    "traversal.use(x*(x + y)**2 + 1, expand, level=1)",
    "traversal.bottom_up(sin(x + y)*2, lambda e: e.expand(trig=True))",
    "Derivative._sort_variable_count([(f(x), 1), (y, 2), (x, 1), (y, 1)])",
    "Derivative._sort_variable_count([(f(x).diff(x), 1), (x, 1)])",
    "radsimp.expand_numer((x + 1)**2/(y*(y + 1)))",
    "radsimp.expand_denom((x + 1)**2/(y*(y + 1)))",
    "radsimp.expand_fraction((x + 1)**2/(y*(y + 1)))",
    "expand((exp(x*z) - exp(y*z))/exp(z*(x + y)), numer=True, exact=True)",
]


def run(name, src):
    M = import_compat(name)
    ns = dict(vars(M))
    ns["symbol"] = importlib.import_module(name + ".core.symbol")
    ns["traversal"] = importlib.import_module(name + ".core.traversal")
    ns["radsimp"] = importlib.import_module(name + ".simplify.radsimp")
    x, y, z = M.symbols("x y z")
    ns.update(x=x, y=y, z=z, f=M.Function("f"))
    try:
        return str(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", type(e).__name__)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run("sympy_bela", src) == run("sympy", src)
