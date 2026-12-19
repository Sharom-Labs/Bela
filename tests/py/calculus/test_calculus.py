"""sympy.calculus (AccumBounds, finite differences, Euler-Lagrange,
singularities, util) against SymPy on random and handpicked cases."""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

BOUNDS = [
    "B(1, 2)", "B(-1, 1)", "B(0, 2)", "B(-2, 0)", "B(-3, -2)", "B(1, oo)",
    "B(-oo, 1)", "B(-oo, oo)", "B(0, oo)", "B(-oo, 0)", "B(S.Half, 3)",
    "B(-1, Rational(1, 2))", "B(0, pi)",
]  # fmt: skip
OTHERS = [
    "0", "1", "2", "-3", "Rational(1, 2)", "oo", "-oo", "zoo", "x", "a",
    "pi", "sqrt(2)",
]  # fmt: skip
OPS = ["+", "-", "*", "/", "**"]


def cases():
    rng = random.Random(11)
    out = []
    for _ in range(400):
        a = rng.choice(BOUNDS)
        b = rng.choice(BOUNDS + OTHERS)
        op = rng.choice(OPS)
        out.append(f"({a}) {op} ({b})" if rng.random() < 0.5 else f"({b}) {op} ({a})")
    for _ in range(60):
        a = rng.choice(BOUNDS)
        f = rng.choice(["sin", "cos", "tan", "cot", "exp", "log", "abs", "Abs"])
        out.append(f"{f}({a})")
    for _ in range(60):
        a, b = rng.choice(BOUNDS), rng.choice(BOUNDS + OTHERS[:8])
        rel = rng.choice(["<", "<=", ">", ">="])
        out.append(f"({a}) {rel} ({b})")
    return out


CASES = sorted(set(cases())) + [
    "(x**2 + 2*x + 1).subs(x, B(-1, 1))",
    "B(a, a + 1) + 1", "B(a, a + 1) - a", "B(a, a + 1)*2", "B(a, a + 1)*x",
    "B(a, a + 1)/a", "a + B(1, 2)",
    "Add(x, B(1, 2), 3)",
    "Mul(x, B(1, 2), 3)",
    "Mul(0, B(-1, 1), x)",
    "0**B(a, a + S.Half)",
    "(0**B(a, a + S.Half)).subs(a, 0)",
    "B(0, 3).intersection(B(1, 4))",
    "B(0, 3).intersection(FiniteSet(1, 5))",
    "B(0, 3).union(B(-1, 2))",
    "1 in B(1, 2)",
    "sin(oo)", "cos(-oo)", "tan(oo)", "sec(oo)", "csc(-oo)", "cot(oo)",
    "B(1, 1)",
    "B(2, 1)",
    "B(1, 2).delta",
    "B(1, 2).mid",
    "finite_diff_weights(2, [-1, 0, 1], 0)",
    "finite_diff_weights(3, [Rational(-3, 2), -S.Half, S.Half, Rational(3, 2)], 0)",
    "apply_finite_diff(1, [x - h, x, x + h], [f(x - h), f(x), f(x + h)], x)",
    "f(x).diff(x, 2).as_finite_difference()",
    "f(x).diff(x).as_finite_difference(h)",
    "f(x, y).diff(x, y).as_finite_difference(wrt=x)",
    "differentiate_finite(f(x)*g(x).diff(x), x)",
    "euler_equations(f(x).diff(x)**2/2 - f(x)**2, f(x), x)",
    "euler_equations(f(x).diff(x, 2)**2 + x*f(x), [f(x)], [x])",
    "periodicity(sin(3*x) + cos(2*x), x)",
    "periodicity(tan(x)**2, x)",
    "periodicity(Abs(sin(x)), x)",
    "periodicity(x**2, x)",
    "periodicity(Mod(2*x + 1, 3), x)",
    "periodicity(sin(x*y), x)",
    "lcim([S.Half, S(2), S(3)])",
    "lcim([pi/2, pi/3])",
    "lcim([S.One, pi])",
    "not_empty_in(FiniteSet(x, 2*x).intersect(Interval(1, 2)), x)",
    "not_empty_in(FiniteSet(x/(x - 1)).intersect(S.Reals), x)",
    "is_increasing(x**3, S.Reals)",
    "is_strictly_decreasing(1/x, Interval.open(0, oo))",
    "is_monotonic(x**2, Interval(1, 2))",
    "singularities(1/(x**2 - 1), r)",
    "singularities(log(r - 1), r)",
    "singularities(atanh(r), r)",
    "continuous_domain(log(x) + sqrt(1 - x), x, S.Reals)",
    "function_range(x**2 - 2*x, x, Interval(0, 3))",
    "function_range(1/x, x, Interval(1, 2))",
    "stationary_points(x**3 - 3*x, x)",
    "maximum(-x**2 + 4*x, x)",
    "minimum(x**2 - 2*x, x, Interval(2, 3))",
    "is_convex(x**2, x)",
    "is_convex(1/x, x, domain=Interval.open(0, oo))",
]  # fmt: skip


def run(M, src):
    ns = public(M, "__")
    ns.update(vars(M.calculus.util))
    ns.update(vars(M.calculus.finite_diff))
    ns.update(
        B=M.AccumBounds,
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        h=M.Symbol("h"),
        a=M.Symbol("a", real=True),
        r=M.Symbol("r", real=True),
        f=M.Function("f"),
        g=M.Function("g"),
    )
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"
    if isinstance(r, (bool, type(None))):
        return r
    if isinstance(r, list):
        return repr(r)
    return M.srepr(r)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
