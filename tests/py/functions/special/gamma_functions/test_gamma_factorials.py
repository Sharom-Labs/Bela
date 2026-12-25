"""factorial, factorial2, binomial, rf, ff, gamma, loggamma, polygamma and
zeta against SymPy."""

import subprocess
import sys

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions
from module_namespace import public


@pytest.mark.slow
def test_gamma_and_factorial_keep_unbuildably_large_exact_values_held():
    # On a regression, an unrecoverable allocator error must kill just this
    # child, not the test runner.
    result = subprocess.run(
        [
            sys.executable,
            "-c",
            (
                "from sympy_bela.sympy import Integer, factorial, gamma\n"
                "n = Integer(13500110328856)\n"
                "for function in (gamma, factorial):\n"
                "    value = function(n)\n"
                "    assert value.func is function and value.args == (n,)\n"
            ),
        ],
        capture_output=True,
        text=True,
        timeout=10,
        check=False,
    )
    assert result.returncode == 0, result.stderr


# Last digits that SymPy rounds wrong.
DIGIT_ADOPTIONS = load_adoptions("evalf_digits_adoptions.json")

CASES = [
    # factorial
    "factorial(1)",
    "factorial(5)",
    "factorial(20)",
    "factorial(33)",
    "factorial(100)",
    "factorial(1000)",
    "factorial(-1)",
    "factorial(-5)",
    "factorial(-oo)",
    "factorial(zoo)",
    "factorial(nan)",
    "factorial(Rational(1, 2))",
    "factorial(2.5)",
    "factorial(0.0)",
    "factorial(3.0)",
    "factorial(-2.5)",
    "factorial(x)",
    "factorial(n)",
    "factorial(x + 1)",
    "factorial(I)",
    "factorial(sqrt(2))",
    "factorial(x).diff(x)",
    "factorial(x**2).diff(x)",
    "factorial(x).subs(x, 4)",
    "factorial(x).subs(x, Rational(1, 2))",
    "factorial(n).is_integer",
    "factorial(n).is_positive",
    "factorial(k).is_integer",
    "factorial(k).is_even",
    "factorial(k).is_composite",
    "factorial(m).is_even",
    "factorial(m).is_composite",
    "factorial(m).is_odd",
    "factorial(m).is_prime",
    "factorial(p).is_real",
    "factorial(r).is_real",
    "factorial(ni).is_real",
    "factorial(x).args",
    "factorial(x).func",
    "factorial(x, evaluate=False)",
    "factorial(5, evaluate=False)",
    "factorial(x)**2 + factorial(y)",
    "factorial(sqrt(2)).evalf()",
    "factorial(sqrt(2)).evalf(30)",
    "factorial(I).evalf()",
    "factorial(pi).n(50)",
    "factorial(-pi).evalf()",
    "factorial(x).evalf(subs={x: 2.5})",
    # factorial2
    "factorial2(0)",
    "factorial2(1)",
    "factorial2(7)",
    "factorial2(8)",
    "factorial2(51)",
    "factorial2(-1)",
    "factorial2(-3)",
    "factorial2(-5)",
    "factorial2(-7)",
    "factorial2(-2)",
    "factorial2(Rational(1, 2))",
    "factorial2(2.0)",
    "factorial2(oo)",
    "factorial2(nan)",
    "factorial2(zoo)",
    "factorial2(x)",
    "factorial2(n).is_integer",
    "factorial2(n).is_positive",
    "factorial2(k).is_even",
    "factorial2(k).is_odd",
    "factorial2(od).is_odd",
    "factorial2(od).is_integer",
    "factorial2(ev).is_even",
    "factorial2(ev).is_odd",
    "factorial2(x).is_integer",
    "factorial2(x).diff(x)",
    # binomial
    "binomial(5, 2)",
    "binomial(5, 0)",
    "binomial(5, 5)",
    "binomial(5, 7)",
    "binomial(5, -1)",
    "binomial(-5, 2)",
    "binomial(-5, 3)",
    "binomial(100, 50)",
    "binomial(10**20, 3)",
    "binomial(Rational(1, 2), 3)",
    "binomial(Rational(-1, 2), 4)",
    "binomial(2.5, 2)",
    "binomial(3.0, 2)",
    "binomial(3, 2.0)",
    "binomial(1.5, 0.5)",
    "binomial(1.5, 2.5)",
    "binomial(pi, 3)",
    "binomial(I + 1, 3)",
    "binomial(sqrt(2), 2)",
    "binomial(x, 0)",
    "binomial(x, 1)",
    "binomial(x, 2)",
    "binomial(x, -1)",
    "binomial(x, x)",
    "binomial(x, x - 1)",
    "binomial(n, n)",
    "binomial(n, n - 1)",
    "binomial(p, p)",
    "binomial(n, k)",
    "binomial(x, y)",
    "binomial(x, Rational(1, 2))",
    "binomial(3, Rational(1, 2))",
    "binomial(-2, Rational(1, 2))",
    "binomial(Rational(1, 2), Rational(1, 3))",
    "binomial(n, -2)",
    "binomial(n, k).is_integer",
    "binomial(n, Rational(1, 2)).is_integer",
    "binomial(x, y).is_integer",
    "binomial(n, k).is_nonnegative",
    "binomial(m, k).is_nonnegative",
    "binomial(n, ev).is_nonnegative",
    "binomial(n, od).is_nonnegative",
    "binomial(n, k).is_negative",
    "binomial(x, y).diff(x)",
    "binomial(x, y).diff(y)",
    "binomial(x, 3).diff(x)",
    "binomial(x, y).subs({x: 6, y: 2})",
    "binomial(x, 2).subs(x, 7)",
    "binomial(x, y).evalf(subs={x: 5.5, y: 2.25})",
    "binomial(sqrt(2), sqrt(3)).evalf()",
    "binomial(x, y).args",
    # rf / ff
    "rf(x, 0)",
    "rf(x, 1)",
    "rf(x, 3)",
    "rf(x, -2)",
    "rf(1, x)",
    "rf(1, 5)",
    "rf(oo, 3)",
    "rf(-oo, 3)",
    "rf(-oo, 4)",
    "rf(oo, -2)",
    "rf(-2, Rational(1, 2))",
    "rf(x, Rational(1, 2))",
    "rf(Rational(1, 2), 4)",
    "rf(-2, 3)",
    "rf(-2, -3)",
    "rf(0, -3)",
    "rf(2.5, 3)",
    "rf(1.5, 2.5)",
    "rf(nan, 3)",
    "rf(x, nan)",
    "rf(n, k).is_integer",
    "rf(n, ni).is_integer",
    "rf(x, y)",
    "rf(x, y).diff(x)",
    "rf(x, 3).diff(x)",
    "rf(x, y).subs(y, 2)",
    "ff(x, 0)",
    "ff(x, 3)",
    "ff(x, -2)",
    "ff(x, x)",
    "ff(n, n)",
    "ff(5, 3)",
    "ff(5, 5)",
    "ff(5, 7)",
    "ff(-2, 3)",
    "ff(3, -4)",
    "ff(-1, -1)",
    "ff(-3, Rational(1, 2))",
    "ff(2.0, 2)",
    "ff(1.5, 2.5)",
    "ff(oo, 2)",
    "ff(-oo, 3)",
    "ff(nan, 2)",
    "ff(n, k).is_integer",
    "ff(x, y).is_integer",
    "RisingFactorial(x, 2)",
    "FallingFactorial(x, 2)",
    "rf(x, y).func",
    "rf(sqrt(2), sqrt(3)).evalf()",
    "ff(sqrt(2), sqrt(3)).evalf()",
    "ff(x, y).evalf(subs={x: 4.5, y: 1.5})",
    # gamma
    "gamma(5)",
    "gamma(-3)",
    "gamma(Rational(-7, 2))",
    "gamma(Rational(201, 2))",
    "gamma(Rational(1, 3))",
    "gamma(-oo)",
    "gamma(zoo)",
    "gamma(2.0)",
    "gamma(-3.0)",
    "gamma(2.5)",
    "gamma(-1.5)",
    "gamma(0.5)",
    "gamma(1e5)",
    "gamma(Float(1.5, 30))",
    "gamma(I)",
    "gamma(x)",
    "gamma(x + 1)",
    "gamma(x).diff(x)",
    "gamma(x**2).diff(x)",
    "gamma(x).diff(x, 2)",
    "gamma(x).subs(x, 4)",
    "gamma(x).subs(x, Rational(7, 2))",
    "gamma(p).is_real",
    "gamma(p).is_positive",
    "gamma(n).is_real",
    "gamma(n).is_positive",
    "gamma(x).is_real",
    "gamma(ni).is_real",
    "gamma(np_).is_real",
    "gamma(-sqrt(2)).is_positive",
    "gamma(-sqrt(3) - 1).is_positive",
    "gamma(sqrt(2)).is_positive",
    "gamma(x).is_positive",
    "gamma(I).evalf()",
    "gamma(I).evalf(30)",
    "gamma(sqrt(2)).evalf(30)",
    "gamma(pi).evalf()",
    "gamma(-pi).evalf()",
    "gamma(1 + I).n(20)",
    "gamma(Rational(1, 3)).evalf()",
    "gamma(Rational(1, 3)).evalf(60)",
    "gamma(x).evalf(subs={x: 0.3})",
    "gamma(x).args",
    "gamma(x).func",
    "1/gamma(x) + gamma(x)**2",
    # loggamma
    "loggamma(1)",
    "loggamma(2)",
    "loggamma(5)",
    "loggamma(0)",
    "loggamma(-3)",
    "loggamma(Rational(1, 2))",
    "loggamma(Rational(3, 2))",
    "loggamma(Rational(7, 2))",
    "loggamma(Rational(-1, 2))",
    "loggamma(Rational(1, 3))",
    "loggamma(oo)",
    "loggamma(-oo)",
    "loggamma(zoo)",
    "loggamma(I*oo)",
    "loggamma(nan)",
    "loggamma(2.5)",
    "loggamma(-2.5)",
    "loggamma(x)",
    "loggamma(k)",
    "loggamma(m)",
    "loggamma(x).diff(x)",
    "loggamma(p).is_real",
    "loggamma(np_).is_real",
    "loggamma(x).is_real",
    "loggamma(I).evalf()",
    "loggamma(sqrt(2)).evalf()",
    "loggamma(-sqrt(2)).evalf()",
    "loggamma(100*pi).evalf()",
    # polygamma / digamma / trigamma
    # orders that are not nonnegative integers: through the Hurwitz zeta
    # function and its derivative
    "polygamma(I, 4).evalf()",
    "polygamma(I, 4).evalf(30)",
    "polygamma(pi, 3).evalf(n=10)",
    "polygamma(2.3, 1.0)",
    "polygamma(-1, 1).evalf(n=10)",
    "polygamma(S.Half, 2 + I).evalf()",
    "polygamma(-3, -2.5)",
    "polygamma(1 + I, 1 - I).evalf(20)",
    "polygamma(Rational(-1, 3), Rational(5, 2)).evalf()",
    "(I / polygamma(I, 4)).rewrite(exp)",
    "polygamma(0, 1)",
    "polygamma(0, 2)",
    "polygamma(0, 5)",
    "polygamma(0, 0)",
    "polygamma(0, -2)",
    "polygamma(1, 1)",
    "polygamma(1, 3)",
    "polygamma(2, 1)",
    "polygamma(2, 4)",
    "polygamma(3, 2)",
    "polygamma(1, Rational(1, 2))",
    "polygamma(2, Rational(1, 2))",
    "polygamma(3, Rational(1, 2))",
    "polygamma(0, Rational(1, 2))",
    "polygamma(0, Rational(3, 2))",
    "polygamma(0, Rational(-1, 2))",
    "polygamma(0, Rational(1, 3))",
    "polygamma(0, Rational(7, 3))",
    "polygamma(0, Rational(-7, 3))",
    "polygamma(0, Rational(1, 4))",
    "polygamma(0, Rational(5, 6))",
    "polygamma(0, Rational(1, 6))",
    "polygamma(0, Rational(1, 7))",
    "polygamma(0, oo)",
    "polygamma(2, oo)",
    "polygamma(0, -oo)",
    "polygamma(0, I*oo)",
    "polygamma(0, -I*oo)",
    "polygamma(1, -oo)",
    "polygamma(0, zoo)",
    "polygamma(nan, 1)",
    "polygamma(-1, x)",
    "polygamma(-1, 3)",
    "polygamma(0, x)",
    "polygamma(x, x)",
    "polygamma(k, 1)",
    "polygamma(k, 2)",
    "polygamma(Rational(1, 2), 2)",
    "polygamma(2.0, 2)",
    "polygamma(0, 2.5)",
    "polygamma(0, x).diff(x)",
    "polygamma(2, x).diff(x)",
    "polygamma(y, x).diff(x)",
    "polygamma(x, 2).diff(x)",
    "polygamma(0, x).subs(x, 3)",
    "polygamma(1, x).subs(x, 2)",
    "polygamma(p1, p).is_real",
    "polygamma(0, p).is_real",
    "polygamma(0, x).is_complex",
    "polygamma(0, r).is_complex",
    "polygamma(0, k).is_complex",
    "polygamma(1, r).is_positive",
    "polygamma(2, p).is_positive",
    "polygamma(2, p).is_negative",
    "polygamma(1, r).is_negative",
    "polygamma(x, y).is_positive",
    "digamma(x)",
    "digamma(1)",
    "digamma(Rational(1, 2))",
    "trigamma(x)",
    "trigamma(1)",
    "digamma(x).diff(x)",
    "polygamma(0, sqrt(2)).evalf()",
    "polygamma(1, I).evalf()",
    "polygamma(3, pi).evalf(30)",
    "polygamma(0, -sqrt(2)).evalf()",
    "polygamma(0, Rational(1, 7)).evalf()",
    "polygamma(0, 2.5).evalf()",
    "polygamma(x, y).evalf(subs={x: 2, y: 0.75})",
    # zeta
    "zeta(3)",
    "zeta(3, 2)",
    "zeta(4, 2)",
    "zeta(x)",
    "zeta(x, 1)",
    "zeta(3, x)",
    "zeta(Rational(1, 2))",
    "zeta(2.0)",
    "zeta(3).evalf()",
    "zeta(3).evalf(50)",
    "zeta(5).n(20)",
    "zeta(x).is_finite",
    "zeta(3).is_finite",
    "zeta(x, y).diff(y)",
    "zeta(-3, x)",
    "zeta(-2, x)",
    "zeta(-1, Rational(1, 3))",
    "zeta(-1, 2.5)",
    "zeta(-1, I)",
    "zeta(Rational(1, 2)).evalf()",
    "zeta(Rational(-5, 2)).evalf(30)",
    "zeta(1.5)",
    "zeta(-0.5)",
    "zeta(Float(1.000001, 30))",
    "zeta(x).evalf(subs={x: 0.5})",
    "zeta(sqrt(2)).evalf(40)",
    "zeta(-sqrt(2)).is_negative",
    "zeta(pi - 4).is_positive",
    "zeta(100.5)",
    # beta / catalan
    "beta(2, 3)",
    "beta(x)",
    "beta(x, y)",
    "beta(Rational(1, 2), Rational(3, 2))",
    "beta(1.5, 2.5)",
    "beta(1.5, 2.0)",
    "beta(2, 2)",
    "beta(Rational(1, 2), Rational(1, 3))",
    "beta(0, x)",
    "beta(0, 2)",
    "beta(1, x)",
    "beta(1, 5)",
    "beta(Rational(2, 3), 1)",
    "beta(x, x + 1)",
    "beta(Rational(-1, 2), Rational(-3, 2))",
    "beta(Rational(-1, 3), Rational(-2, 3))",
    "beta(3, 5)",
    "beta(-2, 3)",
    "beta(2.0, 3)",
    "beta(I, 2)",
    "beta(oo, 2)",
    "beta(x, y).diff(x)",
    "beta(x, y).diff(y)",
    "beta(x).diff(x)",
    "beta(x, y).is_real",
    "beta(p, r).is_real",
    "beta(sqrt(2), pi).evalf()",
    "beta(sqrt(2), pi).evalf(40)",
    "beta(x, y).evalf(subs={x: 0.5, y: 1.25})",
    "beta(x, evaluate=False)",
    "beta(x, y).subs({x: 2, y: 3})",
    "catalan(0)",
    "catalan(5)",
    "catalan(-1)",
    "catalan(-2)",
    "catalan(Rational(1, 2))",
    "catalan(Rational(-1, 2))",
    "catalan(1.5)",
    "catalan(x)",
    "catalan(n).is_integer",
    "catalan(n).is_positive",
    "catalan(m + 3).is_composite",
    "catalan(x).diff(x)",
    "catalan(sqrt(2)).evalf()",
    "catalan(Rational(1, 2)).evalf(30)",
    # expand_func
    "expand_func(gamma(x + Rational(5, 2)))",
    "expand_func(gamma(x + 3))",
    "expand_func(gamma(x - 2))",
    "expand_func(gamma(Rational(7, 3)))",
    "expand_func(gamma(Rational(-4, 3)))",
    "expand_func(gamma(x))",
    "expand_func(gamma(-x + Rational(1, 2)))",
    "expand_func(polygamma(0, 2*x))",
    "expand_func(polygamma(2, 3*x))",
    "expand_func(polygamma(1, x + 3))",
    "expand_func(polygamma(2, x - 2))",
    "expand_func(polygamma(0, x + Rational(1, 2)))",
    "expand_func(polygamma(0, Rational(1, 7)))",
    "expand_func(polygamma(0, Rational(9, 4)))",
    "expand_func(polygamma(-1, x))",
    "expand_func(polygamma(k, x))",
    "expand_func(binomial(x, 3))",
    "expand_func(binomial(x, x - 2))",
    "expand_func(binomial(x, 0))",
    "expand_func(binomial(x, -2))",
    "expand_func(binomial(x, y))",
    "expand_func(binomial(5, y))",
    "expand_func(beta(x, y))",
    "expand_func(beta(x))",
    "expand_func(loggamma(Rational(1, 3)))",
    "expand_func(loggamma(x))",
    "expand_func(zeta(x))",
    "expand_func(zeta(2, x))",
    "expand_func(zeta(x, 0))",
    "expand_func(GoldenRatio)",
    "expand_func(TribonacciConstant)",
    "expand_func(gamma(x - 1) + sin(gamma(x + 2)))",
    "expand_func(gamma(x + 1), deep=False)",
    "expand_func(x**2 + gamma(x + 1)**2)",
    "(gamma(x + 2) + (x + 1)**2).expand(func=True)",
    "expand(gamma(x + 1)*(x + 2), func=True)",
    "expand(gamma(I*x + 1), func=True, complex=True)",
    "rf(Poly(x**2 + 3*x, x), 2)",
    "rf(Poly(x**2 + 3*x, x), -2)",
    "ff(Poly(2*x**2 - 5*x, x), 2)",
    "ff(Poly(x**2 + 3*x, x), -2)",
    "rf(Poly(x*y, x, y), 2)",
    # conjugates and floor-based signs
    "conjugate(gamma(x))",
    "conjugate(gamma(r))",
    "conjugate(gamma(I + 1))",
    "conjugate(loggamma(x))",
    "conjugate(beta(x, y))",
    "conjugate(factorial(x))",
    "conjugate(factorial(r))",
    "conjugate(polygamma(0, x))",
    "conjugate(binomial(x, y))",
    "gamma(ev + Rational(1, 2)).is_positive",
    "gamma(ev - Rational(1, 2)).is_positive",
    "gamma(evn + Rational(1, 2)).is_positive",
    "gamma(evn - Rational(1, 2)).is_positive",
    "gamma(od + Rational(1, 3)).is_positive",
    "gamma(evn + x).is_positive",
    "gamma(2*k + Rational(1, 2)).is_positive",
    # mixed
    "gamma(x)*factorial(x)",
    "factorial(x)/factorial(x - 1)",
    "binomial(x, 2) + binomial(x, 3)",
    "gamma(Rational(1, 2))**2",
    "factorial(3)*gamma(Rational(1, 2))",
    "(gamma(x) + loggamma(x) + polygamma(1, x)).diff(x)",
    "srepr(factorial(x) + gamma(y))",
    "str(binomial(x, y)*rf(x, y))",
]


def _numeric_cases():
    """evalf of each function at seeded random arguments, at 15, 30 and 60
    digits (53, 103 and 203 bits)."""
    import random

    rng = random.Random(7)

    def rat():
        q = rng.choice([1, 2, 3, 4, 7, 10, 97])
        p = rng.randint(-60, 60)
        return f"Rational({p}, {q})"

    def real():
        r = rng.random()
        if r < 0.4:
            return rat()
        if r < 0.6:
            return f"Float({rng.uniform(-30, 30)!r}, {rng.choice([15, 30, 60])})"
        if r < 0.75:
            return rng.choice(
                ["sqrt(2)", "pi", "E", "-sqrt(3)", "EulerGamma", "sqrt(7)/3"]
            )
        if r < 0.85:
            return f"{rng.randint(1, 400)}*pi"
        return rat() + "/1000"

    def cplx():
        return f"{rat()} + {rat()}*I"

    out = []
    for _ in range(120):
        n = rng.choice([15, 30, 60])
        f = rng.choice(["gamma", "loggamma", "factorial", "pg", "binomial", "rf", "ff"])
        a = cplx() if rng.random() < 0.25 else real()
        if f == "pg":
            m = rng.choice([0, 0, 1, 2, 3, 5])
            out.append(f"polygamma({m}, {a}).evalf({n})")
        elif f in ("binomial", "rf", "ff"):
            out.append(f"{f}({a}, {real()}).evalf({n})")
        else:
            out.append(f"{f}({a}).evalf({n})")
    return out


CASES += _numeric_cases()


# On the negative axis `x` is its own conjugate, but loggamma(x) isn't real.
CORRECTED = {"conjugate(loggamma(x))": "conjugate(loggamma(x), evaluate=False)"}


def run(M, c):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        z=M.Symbol("z"),
        p=M.Symbol("p", positive=True),
        p1=M.Symbol("p1", positive=True),
        n=M.Symbol("n", integer=True, nonnegative=True),
        k=M.Symbol("k", integer=True),
        m=M.Symbol("m", integer=True, positive=True),
        ev=M.Symbol("ev", even=True),
        od=M.Symbol("od", odd=True),
        evn=M.Symbol("evn", even=True, negative=True),
        r=M.Symbol("r", real=True),
        ni=M.Symbol("ni", noninteger=True),
        np_=M.Symbol("np_", nonpositive=True, integer=True),
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, tuple):
        return repr(tuple(M.srepr(a) for a in v))
    if getattr(v, "is_Poly", False):
        return repr(v)
    if isinstance(v, (bool, type(None), str, type)):
        return repr(v) if not isinstance(v, type) else v.__name__
    return M.srepr(v) + " | " + str(v)


# `ni` allows infinities; an arbitrary real `r` can hit a gamma pole.
# A noninteger order alone does not rule out an integer factorial value.
UNDECIDED_FACTS = {
    "factorial(ni).is_real",
    "gamma(ni).is_real",
    "rf(n, ni).is_integer",
    "polygamma(1, r).is_positive",
    "polygamma(1, r).is_negative",
    "beta(p, r).is_real",
}


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    if src in UNDECIDED_FACTS:
        expected = "None"
    else:
        expected = adopted_expected(
            DIGIT_ADOPTIONS, src, run(sympy, CORRECTED.get(src, src))
        )
    assert run(sympy_bela, src) == expected
