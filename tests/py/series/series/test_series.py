"""Default-order series of sin, cos, exp and exp(cos) against SymPy. SymPy's
own test_series.py only checks that the two spellings agree; the other
upstream series/order/nseries/lseries/aseries cases run in the SymPy suite."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

def test_abs_of_logarithmic_leading_term_from_the_right():
    x = sympy_bela.Symbol("x")
    f = x * sympy_bela.log(x)
    # On 0 < x < 1 the real logarithm is negative.
    assert sympy_bela.Abs(f).series(x, 0, 4).removeO() == -f


# Module-level setup of each SymPy test file.
PRELUDES = {
    "test_series": "x = Symbol('x')\ny = Symbol('y')\nn = Symbol('n')\nk = Symbol('k')",
}

# (file, test, setup, expression)
CASES = [
    (
        "test_series",
        "test_sin",
        "e1 = sin(x).series(x, 0)\ne2 = series(sin(x), x, 0)",
        "e1",
    ),
    (
        "test_series",
        "test_cos",
        "e1 = cos(x).series(x, 0)\ne2 = series(cos(x), x, 0)",
        "e1",
    ),
    (
        "test_series",
        "test_exp",
        "e1 = exp(x).series(x, 0)\ne2 = series(exp(x), x, 0)",
        "e1",
    ),
    (
        "test_series",
        "test_exp2",
        "e1 = exp(cos(x)).series(x, 0)\ne2 = series(exp(cos(x)), x, 0)",
        "e1",
    ),
]


def run(M, file, setup, expr):
    ns = public(M)
    G = importlib.import_module(f"{M.__name__}.series.gruntz")
    ns.update(
        {
            k: getattr(G, k)
            for k in ("compare", "mrv", "rewrite", "mrv_leadterm", "sign")
        }
    )
    exec(PRELUDES[file], ns)  # noqa: S102
    exec(setup, ns)  # noqa: S102
    r = eval(expr, ns)
    if isinstance(r, tuple):
        return tuple(M.srepr(t) if hasattr(t, "args") else repr(t) for t in r)
    return M.srepr(r) if hasattr(r, "args") else repr(r)


@pytest.mark.parametrize(
    "file, test, setup, expr", CASES, ids=[f"{c[1]}:{c[3]}" for c in CASES]
)
def test_same_as_sympy(file, test, setup, expr, sympy_reference):
    case = (file, setup, expr)
    expected = sympy_reference.expected(
        case, lambda: repr(run(sympy, file, setup, expr))
    )
    actual = sympy_reference.measure(
        "sympy_bela", case, lambda: repr(run(sympy_bela, file, setup, expr))
    )
    assert actual == expected
