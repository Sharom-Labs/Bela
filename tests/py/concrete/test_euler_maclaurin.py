"""Sum.euler_maclaurin with its integral and correction terms, and the
evalf of sums that falls back to it."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Sum(k**4, (k, a, b)).euler_maclaurin(0, 2)",
    "Sum(k**6, (k, a, b)).euler_maclaurin(0, 2)",
    "Sum(1/k**3, (k, 1, oo)).euler_maclaurin(2, 4)",
    "Sum(1/k**2, (k, 1, oo)).euler_maclaurin(3, 3, Rational(1, 10**6))",
    "Sum(exp(-k), (k, 0, oo)).euler_maclaurin(0, 1)",
    "Sum(1/k, (k, 1, oo)).euler_maclaurin(2, 2, 0, False)",
    "Sum(log(k), (k, 1, 10)).euler_maclaurin(2, 1)",
    "N(Sum(log(k)/k**2, (k, 1, oo)), 20)",
    "N(Sum(sqrt(k)/(k**2 + 1), (k, 1, oo)), 15)",
]


def run(M, src):
    ns = public(M)
    ns.update(
        k=M.Symbol("k", integer=True),
        n=M.Symbol("n", integer=True),
        a=M.Symbol("a", integer=True),
        b=M.Symbol("b", integer=True),
    )
    try:
        return str(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_euler_maclaurin(src):
    expected = run(sympy, src)
    # SymPy sorts this term by the number that evalf gives a divergent
    # integral (evalf-gives-numbers-for-divergent-integrals.md).
    integral = "Integral(1/_x, (_x, 3, oo))"
    expected = expected.replace(f"16289/9720 + {integral}", f"{integral} + 16289/9720")
    assert run(sympy_bela, src) == expected
