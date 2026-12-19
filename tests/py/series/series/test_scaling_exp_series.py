"""`exp._eval_nseries` of an argument whose series is a polynomial with
rational coefficients: the truncated series by the recurrence of
`e' = p'*e` rather than expanding `sum(p**i/i!)` (O(n**4) and more in the
order). Against SymPy: fixed cases, a fixed-seed fuzz over compositions,
and the scaling benchmark's `exp(sin(x))` at orders SymPy still finishes.
"""

import math
import random
from fractions import Fraction

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

FIXED = [
    "exp(sin(x))",
    "exp(x)",
    "exp(x/2 + x**3)",
    "exp(tan(x))",
    "exp(sin(x)/3 - x**2)",
    "exp(log(1 + x))",
    "exp(x**2)",
    "exp(1 + x)",
    "exp(asin(x))",
    "exp(exp(x) - 1)",
    "exp(sin(x))*cos(x)",
    "exp(x*exp(x))",
    "exp(-x)",
    "exp(x + O(x**3))",
]
INNER = [
    "sin(x)",
    "tan(x)",
    "x",
    "x**2",
    "log(1 + x)",
    "atan(x)",
    "sinh(x)",
    "exp(x) - 1",
    "x/(1 - x)",
    "sqrt(1 + x) - 1",
    "asin(x)",
    "x**3",
]
OUTER = [
    "exp({})",
    "exp({})*2",
    "exp(({})/3)",
    "exp(-({}))",
    "exp({} + {})",
    "exp(2*({})) + x",
]


def _cases():
    cases = [(src, n) for src in FIXED for n in (1, 2, 3, 5, 8)]
    rng = random.Random(20261101)
    for _ in range(40):
        o = rng.choice(OUTER)
        src = o.format(*[rng.choice(INNER) for _ in range(o.count("{}"))])
        cases.append((src, rng.randint(1, 10)))
    cases.append(("exp(sin(x))", 12))
    return tuple(dict.fromkeys(cases))


CASES = _cases()


def run(M, src, n):
    x = M.Symbol("x")
    try:
        return M.srepr(M.series(eval(src, vars(M) | {"x": x}), x, 0, n))
    except Exception as e:  # noqa: BLE001 - compare the error
        return ["error", type(e).__name__, str(e)]


@pytest.fixture(scope="module")
def series_references(stored_reference_store, request):
    answers = stored_reference_store.expected(
        "SymPy series of exponential compositions at x=0; srepr or exception",
        {"cases": CASES},
        lambda: [run(sympy, src, n) for src, n in CASES],
        test=request.node.nodeid,
    )
    return dict(zip(CASES, answers, strict=True))


@pytest.mark.parametrize(("src", "n"), CASES)
def test_same_as_sympy(src, n, series_references):
    assert run(sympy_bela, src, n) == series_references[src, n]


def _exp_sin_coeffs(n):
    # sin's coefficients, then exp's by e_k = sum(j*p_j*e_(k-j))/k.
    p = [Fraction(0)] * n
    for k in range(1, n, 2):
        p[k] = Fraction((-1) ** (k // 2), math.factorial(k))
    e = [Fraction(1)] + [Fraction(0)] * (n - 1)
    for k in range(1, n):
        e[k] = sum(j * p[j] * e[k - j] for j in range(1, k + 1)) / k
    return e


def test_high_order_coefficients():
    # exp(sin(x)) to O(x**40) is far beyond SymPy in seconds.
    x = sympy.Symbol("x")
    want = sympy.Add(
        *[
            sympy.Rational(c.numerator, c.denominator) * x**k
            for k, c in enumerate(_exp_sin_coeffs(40))
        ],
        sympy.O(x**40),
    )
    xs = sympy_bela.Symbol("x")
    got = sympy_bela.series(sympy_bela.exp(sympy_bela.sin(xs)), xs, 0, 40)
    assert sympy_bela.srepr(got) == sympy.srepr(want)
