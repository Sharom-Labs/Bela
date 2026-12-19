"""``evalf(quad='osc')``: oscillatory quadrature (mpmath's ``quadosc``, Gauss-
Legendre over each period summed with Richardson and Shanks
extrapolation), which used to be ignored: against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    ("Integral(sin(x)/x**2, (x, 1, oo))", 15),
    ("Integral(cos(pi*x + 1)/x, (x, -oo, -1))", 15),
    ("Integral(sin(x)/x, (x, 0, oo))", 15),
    ("Integral(cos(x)/x**2, (x, 1, oo))", 20),
    ("Integral(sin(2*x)/x**2, (x, 1, oo))", 15),
    ("Integral(sin(x)/x**2, (x, 1, 2))", 15),
    ("Integral(x**2, (x, 1, oo))", 15),
]


def run(M, src, n):
    ns = public(M)
    ns["x"] = M.Symbol("x")
    try:
        v = eval(src, ns).evalf(n, quad="osc")
        return M.sstr(v, full_prec=True)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize(("src", "n"), CASES)
def test_quad_osc(src, n, sympy_reference):
    case = (src, n)
    expected = sympy_reference.expected(case, lambda: run(sympy, src, n))
    actual = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, src, n))
    assert actual == expected


x = sympy_bela.Symbol("x")


@pytest.mark.parametrize(
    ("expression", "lo", "hi", "expected"),
    [
        (
            2 * sympy_bela.cos(2 * x + sympy_bela.Rational(1, 3)) / x**2,
            sympy_bela.Rational(1, 2),
            sympy_bela.oo,
            "-0.97877113424745587264793990637560525816",
        ),
        (
            sympy_bela.sin(-3 * x + sympy_bela.Rational(2, 5)) / x,
            -sympy_bela.oo,
            -sympy_bela.Rational(2, 3),
            "0.19660053923507967543935127289097258623",
        ),
    ],
)
def test_inverse_power_oscillatory_tails_on_either_half_line(
    expression, lo, hi, expected
):
    from time import perf_counter

    # Independent 50-digit, period-split quadrature at these exact bounds.
    start = perf_counter()
    got = sympy_bela.Integral(expression, (x, lo, hi)).evalf(30, quad="osc")
    assert perf_counter() - start < 0.12
    assert abs(got - sympy_bela.Float(expected, 38)) < sympy_bela.Float("1e-28", 35)
