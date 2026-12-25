"""betainc, betainc_regularized and the incomplete gamma functions against
SymPy: evaluation, derivatives, rewrites, conjugates and evalf."""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "betainc(a, b, x1, x2).diff(x1)",
    "betainc(a, b, x1, x2).diff(x2)",
    "betainc(a, b, x1, x2).diff(a)",
    "betainc_regularized(a, b, x1, x2).diff(x2)",
    "betainc(a, b, x1, x2).rewrite(hyper)",
    "betainc_regularized(a, b, x1, x2).rewrite(hyper)",
    "conjugate(betainc(a, b, x1, x2))",
    "betainc(r, r, r, r).is_real",
    "betainc(a, b, 0, 1).is_real",
    "betainc(1, 2, 0, S.Half).evalf()",
    "betainc(1, 2, S.Half, S.Half).evalf()",
    "betainc_regularized(2, 3, 0, Rational(1, 3)).evalf(30)",
    "beta(x, y).rewrite(Integral).args[1][1:]",
    *[
        f"lowergamma({a}, x)"
        for a in [
            "0",
            "1",
            "2",
            "5",
            "Rational(3, 2)",
            "Rational(-1, 2)",
            "Rational(-3, 2)",
            "s",
        ]
    ],
    *[
        f"uppergamma({a}, x)"
        for a in [
            "0",
            "1",
            "2",
            "5",
            "Rational(3, 2)",
            "Rational(-1, 2)",
            "Rational(-3, 2)",
            "-1",
            "-3",
            "s",
        ]
    ],
    "uppergamma(s, oo)",
    "uppergamma(s, nan)",
    "uppergamma(s, x).rewrite('tractable')",
    "conjugate(uppergamma(s, 0))",
    "lowergamma(s, exp_polar(4*pi*I)*x)",
    "uppergamma(s, exp_polar(4*pi*I)*x)",
    "lowergamma(s, 0, evaluate=False).is_zero",
    "lowergamma(x, y).is_meromorphic(x, 1)",
    "lowergamma(3, y).is_meromorphic(y, 1)",
]


def _numeric_cases():
    rng = random.Random(9)
    out = []
    for _ in range(40):
        a = f"Rational({rng.randint(-15, 15)}, {rng.choice([1, 2, 3, 4])})"
        z = f"Rational({rng.randint(1, 60)}, {rng.choice([1, 5, 10])})"
        f = rng.choice(["lowergamma", "uppergamma"])
        out.append(f"{f}({a}, {z}).evalf({rng.choice([15, 30])})")
    return out


CASES += _numeric_cases()


def run(M, c):
    ns = public(M)
    for v in ["a", "b", "s", "x", "y", "x1", "x2"]:
        ns[v] = M.Symbol(v)
    ns.update(r=M.Symbol("r", real=True), p=M.Symbol("p", positive=True))
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    if isinstance(v, (bool, type(None), str)):
        return repr(v)
    return M.srepr(v) + " | " + str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("m,n,expected", [(5, -3, None), (5, -5, True), (5, -6, True), (2, -2, True)])
def test_beta_real_at_cancellable_gamma_poles(m, n, expected):
    # beta(m, z) has poles at z = 0, -1, ..., -(m-1) when m is
    # fixed; at z <= -m, its rational continuation is finite and real.
    assert sympy_bela.beta(m, n).is_real is expected
    assert sympy_bela.beta(n, m).is_real is expected
