"""Polynomial functions (`factor`, `gcd`, `cancel`, ...) behave as SymPy's:
each case runs in both libraries and must give the same result, structure
and Python types included (or the same error). `bench/polys_fuzz.py` checks
random inputs the same way."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from regular_rational_adoptions import regular_rational_expected

CASES = [
    # ExpBase.as_numer_denom of exp_polar: a negative exponent goes below.
    "cancel(1 + exp_polar(-x))",
    "cancel(1 + exp_polar(-1))",
    "(1 + exp_polar(-x)).as_numer_denom()",
    "factor(x**2 - 1)",
    "factor(x**4 + 4)",
    "factor(x**6 - 1)",
    "factor(x**15 + 1)",
    "factor(2*x**2 + 4*x + 2)",
    "factor(x**2/2 - y**2/8)",
    "factor((x**2 - y**2)/(x**2 + 2*x*y + y**2))",
    "factor(x**3*y - x*y**3 + x**2*z - y**2*z)",
    "factor(sin(x)**2 - 1)",
    "factor(exp(2*x) - 1)",
    "factor(x**2 - 2)",
    "factor(1/x + 1/y)",
    "factor(x**4 - 3*x**2 + 1)",
    "factor((x + 1)**3*(x - 2)**2 - (x + 1)**2)",
    "factor(6*x**5 + 16*x**4 - 26*x**3 - 72*x**2 - 12*x + 32)",
    "factor(x**(2*n) - 1)",
    "factor(2**x*(x**2 - 1))",
    "factor(sqrt(x)**3 - sqrt(x))",
    "factor(0)",
    "factor(7)",
    "factor(x)",
    "factor(Eq(x**2 - 1, 0))",
    "factor_list(2*x**3 - 2*x)",
    "factor_list(x**2*y**3*(x + y)**2)",
    "factor_list(4*(x + 1)**2*(y - 1))",
    "factor_list(x**2/3 - 3)",
    "factor_list(x/(x + 1))",
    "sqf((x + 1)**2*(x - 1))",
    "sqf(x**5 - x**3 - x**2 + 1)",
    "sqf(2*y**2*(x**3*y - 4)**2)",
    "sqf_list(x**5 - x**3 - x**2 + 1)",
    "sqf_list(y**2*(x**3*y - 4)**2*(6*x**2 + 1))",
    "gcd(x**2 - 1, x**2 + 2*x + 1)",
    "gcd(6*x**2 + 12*x + 6, 4*x + 4)",
    "gcd(x**2/2 - S(1)/2, x/3 + S(1)/3)",
    "gcd(x*y**2 + x**2*y, x**2*y**2)",
    "gcd(12, 18)",
    "gcd(sqrt(2), 2*sqrt(2))",
    "gcd(0, x)",
    "gcd([x**2 - 1, x**2 - 2*x + 1, x - 1])",
    "lcm(x**2 - 1, x + 1)",
    "lcm(6*x, 4*x**2)",
    "lcm(x/2, x**2/3)",
    "lcm(4, 6)",
    "cancel((x**2 - 1)/(x - 1))",
    "cancel((2*x + 2)/(4*x + 4))",
    "cancel((x**2 - y**2)/(x - y) + 1)",
    "cancel(1/x + 1/y)",
    "cancel((exp(2*x) - 1)/(exp(x) - 1))",
    "cancel(exp(-x)*(exp(x) + 1))",
    "cancel(3)",
    "together(1/x + 1/y)",
    "together(1/(x + 1) + 1/(x - 1))",
    "together(x/2 + y/3)",
    "together(sin(x)/x + 1/y)",
    "together(1/x + 1/(x*y))",
    "factor(x**2*y - y, x)",
    "factor(x**2 + (y + z)*x + y*z, x)",
    "factor(x**2 - y**2, y)",
    "factor(x**2 - y**2, x, y)",
    "factor(x**2 - y**2, (y, x))",
    "factor_list(z*x**2 - z, x)",
    "factor_list(2*y*x**2 - 2*y, x)",
    "sqf(y*(x + 1)**2*(x - 1), x)",
    "sqf_list(y**2*(x + 1)**2, x)",
    "gcd(y*x**2 - y, y*x + y, x)",
    "gcd(x*y + y, x + 1, y)",
    "lcm(y*x - y, x**2 - 1, x)",
    "cancel((y*x**2 - y)/(x - 1), x)",
    "factor(x*y, x)",
    "factor(sin(y)*x**2 - sin(y), x)",
    "gcd(x**2 + 1, x - I)",
    "cancel((x**2 + 1)/(2*I*x + 2))",
    "sqf((x + I)**2*(x - 1))",
    "lcm(x + I, x**2 + 1)",
    "(x**2 - 1).factor()",
    "((x**2 - 1)/(x - 1)).cancel()",
    "(1/x + 1/y).together()",
    "factor(2.0*x**2 - 2)",
    "factor(x**2*1.5 + 3.0*x*y)",
    "factor(1.0*x**2 + 2.0*x*I + 1)",
    "factor_list(0.5*x**2 - 0.5)",
    "gcd(2.0*x**2 - 2, x - 1.0)",
    "gcd(x**2 + 0.5*x, x)",
    "lcm(1.5*x, 3*x**2)",
    "cancel((x**2 - 1.0)/(x - 1))",
    "cancel((0.5*x**2 + x)/(x*y))",
    "sqf((x - 1.5)**2*(x + 2))",
    "sqf_list(x**2 - 2.0*x + 1)",
    "together(1/x + 0.5)",
    # A Float and an equal Integer in sort keys are unordered, as in Python.
    "(x - 1)*(1.0*x - 1.0)**2",
    "factor((4*x**2 - 4.0)**2*(x - 1), x, y)",
    # SymPy's factorization over RR[z] mixes QQ[z] and RR[z] elements.
    "factor((x**2 + 0.25*y*z)*(x - y), x, y)",
    "factor_list(1.5*x*z + y, x, y)",
    # RR[z]: dmp gcds go through QQ[z], dup gcds stay inexact.
    "sqf((0.25*x*y**3 + y**2 + 1)*(3.0*y**2*z**3 + 2*y**2 - 4*z**2)**2, x, y)",
    "gcd((0.25*x*y**2 + x*z)*(y - z), (y - 0.25*z)*x*(y - z), x, y)",
    "cancel((0.25*x*y**2 + x*z)*(y - z)/((y - 0.25*z)*x*(y - z)), x, y)",
    # cancel signsimps first; together multiplies in SymPy's argument order.
    (
        "cancel(((-2.0)*x**5 + 4*x**3 - x)*(0.0025*x**4 + 0.25*x**3 - x + 1)**3"
        "*(22*x/7 - 2)**2*(x**5 + 3*x**4/7))"
    ),
    (
        "factor((1.5*y)*(4*y**5 + 1.5*x)**2*(3*x**4 - 2*y**4)**3"
        "*(4*y*x - 2*x*y**2/3 - 0.75*x**3*y)**3*(x*y**3 - 2*y**3 + 1)*(9*x/7 + 2*y/5)**3, x, y)"
    ),
    "factor(x**2 + 1, gaussian=True)",
    "factor_list(1/(x + 1) + x)",
]


def run(lib, src):
    x, y, z = lib.symbols("x y z")
    n = lib.Symbol("n", integer=True)
    ns = public(lib)
    ns.update(x=x, y=y, z=z, n=n)
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__)
    return _describe(lib, r)


def _describe(lib, r):
    if isinstance(r, tuple):
        return tuple(_describe(lib, a) for a in r)
    if isinstance(r, list):
        return [_describe(lib, a) for a in r]
    if isinstance(r, int):
        return ("int", r)
    return (type(r).__name__, lib.srepr(r))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    expected = regular_rational_expected(("polys", src), run(sympy, src))
    assert run(sympy_bela, src) == expected
