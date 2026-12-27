"""fps, FormalPowerSeries and the algorithms of sympy.series.formal against
SymPy, on cases from SymPy's sympy/series/tests/test_formal.py and more.
Results holding dummies compare by str."""

import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

PRELUDE = """
from {M}.series.formal import (rational_algorithm, rational_independent,
    simpleDE, exp_re, hyper_re, FormalPowerSeries)
x, y, z = symbols('x y z')
n, m, k = symbols('n m k', integer=True)
f, r = Function('f'), Function('r')
f1, f2, f3 = fps(sin(x)), fps(exp(x)), fps(cos(x))
"""

CASES = [
    "list(simpleDE(exp(x), x, f))[:2]",
    "fps(x**2 + x + 1)",
    "fps(x**2 + x + 1)[:4]",
    "fps(log(1 + x))",
    "fps(log(1 + 1/x), x)",
    "(f1 + f2).truncate()",
    "f1 + x",
    "-f3",
    "(-f3).truncate()",
    "f1 * f3",
    "f1.product(f3, x).polynomial(4)",
    "f2.coeff_bell(3)",
    "f1.zero_coeff()",
]


def show(M, r):
    if isinstance(r, (list, tuple)):
        return [show(M, t) for t in r]
    return str(r)


def run(M, expr):
    ns = public(M)
    exec(PRELUDE.format(M=M.__name__), ns)  # noqa: S102
    try:
        return show(M, eval(expr, ns))
    except (ValueError, TypeError, NotImplementedError, AttributeError) as e:
        return type(e).__name__


@pytest.mark.parametrize("expr", CASES)
def test_same_as_sympy(expr, sympy_reference):
    case = ["formal", expr]
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, expr))
    expected = json.loads(
        sympy_reference.expected(case, lambda: json.dumps(run(sympy, expr)))
    )
    assert got == expected


@pytest.mark.parametrize(
    ("name", "point", "direction"),
    [("acosh", 1, "+"), ("asin", -1, "+"), ("acos", 1, "-"), ("exp", 2, "+")],
)
def test_puiseux_terms_use_the_local_coordinate(name, point, direction):
    import mpmath

    s = sympy_bela
    x = s.Symbol("x")
    f = getattr(s, name)(x)
    if name == "exp":
        f *= s.sqrt(x - point)
    result = s.fps(f, x, point, dir=direction).truncate(3).removeO()
    with mpmath.workdps(30):
        t = mpmath.mpf("0.01")
        z = point + t if direction == "+" else point - t
        expected = getattr(mpmath, name)(z)
        if name == "exp":
            expected *= mpmath.sqrt(t)
        actual = result.subs(x, s.Rational(str(z))).evalf(25)
        assert abs(mpmath.mpf(str(actual)) - expected) < t**3
