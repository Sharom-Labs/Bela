"""Expr.equals of symbolic differences against SymPy: the end of its
algorithm, where Expr.is_constant evaluates the difference at random
points and differentiates it.

bela draws its points as SymPy does right after
``sympy.core.random.seed(0)``, so SymPy is seeded before each case."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from sympy.core.random import seed


def namespace(m):
    ns = public(m, "__")
    ns["x"], ns["y"] = m.symbols("x y")
    ns["p"] = m.Symbol("p", positive=True)
    ns["r"] = m.Symbol("r", real=True)
    ns["n"] = m.Symbol("n", integer=True)
    return ns


NS = {m: namespace(m) for m in (sympy, sympy_bela)}


def run(m, case):
    if m is sympy:
        seed(0)
    try:
        return str(eval(case, NS[m]))
    except Exception as e:  # noqa: BLE001
        return f"{type(e).__name__}: {e}"


# SymPy's result doesn't depend on its random points.
STABLE = [
    "log(x**2).equals(2*log(x))",
    "(log(x**2) - 2*log(x)).equals(0)",
    "(log(x**2) - 2*log(x)).equals(0, failing_expression=True)",
    "(log(r**2) - 2*log(r)).equals(0)",
    "(log(x*y) - log(x) - log(y)).equals(0)",
    "exp(log(x)).equals(x)",
    "log(exp(x)).equals(x)",
    # True with assumptions
    "sqrt(p**2).equals(p)",
    "(log(p**2) - 2*log(p)).equals(0)",
    "(log(p*x) - log(p) - log(x)).equals(0)",
    "Abs(p).equals(p)",
    "sqrt(r**2).equals(Abs(r))",
    "log(exp(r)).equals(r)",
    "(re(r) - r).equals(0)",
    # True by simplification
    "(sqrt(x)**2).equals(x)",
    "((x + 1)**2).equals(x**2 + 2*x + 1)",
    "(exp(x + y) - exp(x)*exp(y)).equals(0)",
    "(Abs(x*y) - Abs(x)*Abs(y)).equals(0)",
    "(sign(x)*Abs(x) - x).equals(0)",
    # False at 0 and 1, or at a random real point
    "(x - y).equals(0)",
    "(x + 1).equals(0)",
    "(exp(x) - 1).equals(0)",
    "(sin(x) - x).equals(0)",
    "(sqrt(x**2) + x).equals(0)",
    "(x/(x + 1) - 1).equals(0)",
    "(floor(x) - x).equals(0)",
    "(Abs(x) - 1).equals(0)",
    # Mod(0, 0) at 0 is a ZeroDivisionError, so no point is tried
    "(x % y).equals(y % x)",
    "(x % y - x).equals(0)",
]

# Expr._random on its own: the first draws after seed(0).
SAMPLES = [
    "(x**2 + 1)._random()",
    "(x**2)._random(None, -1, 0, 1, 0)",
    "sqrt(2)._random()",
    "exp(x)._random(3)",
    "lucas(n)._random(2, -2, 0, -1, 1)",
    "Piecewise((Max(x, y), r > 0))._random()",
]


@pytest.mark.parametrize("case", STABLE + SAMPLES)
def test_equals_matches_sympy(case):
    assert run(sympy_bela, case) == run(sympy, case)


def test_is_constant_leaves_random_state_alone():
    """is_constant's sample points must not shift a later _random()."""
    x = sympy_bela.Symbol("x")
    before = str((x**2 + 1)._random())
    (sympy_bela.sin(x) ** 2 + sympy_bela.cos(x) ** 2).is_constant()
    assert str((x**2 + 1)._random()) == before


# Where the oracle's samples cannot decide, pin the unequal values at an
# admissible point, including for the failing_expression forms.
@pytest.mark.parametrize(
    "lhs, rhs, symbol, point, difference, failing",
    [
        ("asin(sin(x))", "x", "x", "pi", "-pi", False),
        ("atan(tan(x))", "x", "x", "pi", "-pi", False),
        ("1/x - 1/sqrt(x**2)", "0", "x", "-1", "-2", False),
        ("sqrt(1/x) - 1/sqrt(x)", "0", "x", "-1", "2*I", False),
        ("sqrt(x**2 + 2*x + 1) - x - 1", "0", "x", "-2", "2", False),
        ("sqrt(x**2)", "Abs(x)", "x", "I", "I - 1", False),
        ("sqrt(x**2) - Abs(x)", "0", "x", "I", "I - 1", True),
        ("re(x) - x", "0", "x", "I", "-I", False),
        ("conjugate(x) - x", "0", "x", "I", "-2*I", False),
        ("Abs(x)**2 - x**2", "0", "x", "I", "2", False),
        ("sqrt(x**4) - x**2", "0", "x", "I", "2", False),
        ("(x**3)**Rational(1, 3) - x", "0", "x", "-1", "(3 + I*sqrt(3))/2", False),
        ("sqrt(x**2)", "x", "x", "-1", "2", False),
        ("sqrt(x**2) - x", "0", "x", "-1", "2", False),
        ("sqrt(x**2) - x", "0", "x", "-1", "2", True),
        ("Abs(x) - x", "0", "x", "-1", "2", False),
        ("(x**2)**Rational(1, 2) - x", "0", "x", "-1", "2", False),
        ("Abs(r) - r", "0", "r", "-1", "2", False),
        ("sqrt(r**2) - r", "0", "r", "-1", "2", False),
        ("sqrt(x**2) - x + 1", "0", "x", "-1", "3", False),
        ("x*(sqrt(x**2) - x)", "0", "x", "-1", "-2", False),
        ("(x - 1)*(sqrt(x**2) - x)", "0", "x", "-1", "-4", False),
    ],
)
def test_equals_with_counterexample(lhs, rhs, symbol, point, difference, failing):
    ns = NS[sympy_bela]
    a, b, x, at, want = (
        sympy_bela.sympify(eval(t, ns)) for t in (lhs, rhs, symbol, point, difference)
    )
    assert x.is_real is not True or at.is_real is True
    left, right = a.subs(x, at), b.subs(x, at)
    assert left.is_finite is True and right.is_finite is True
    assert sympy_bela.expand_complex(left - right - want).expand().is_zero is True
    assert want.is_zero is False
    assert a.equals(b, failing_expression=failing) is False
