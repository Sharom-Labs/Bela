"""heurisch numbers its terms in the order SymPy's ``terms`` set iterates
(CPython's hash table under the test hash seed). With inexact
coefficients that order decides whether a Float tangent's ansatz solves
(else manualintegrate's ``log(cos)``) and whether an ``lcm`` over ``RR[p]``
fails to divide."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import (
    assert_same_or_as_good,
    plain_integral,
    with_exact_numbers,
)
from module_namespace import public
from reference_outcome import expected_outcome


def names(module):
    ns = public(module)
    ns["heurisch"] = __import__(
        module.__name__ + ".integrals.heurisch", fromlist=["x"]
    ).heurisch
    for name, kw in [
        ("x", {}),
        ("y", {}),
        ("p", {"positive": True}),
        ("r", {"real": True}),
        ("o", {"odd": True}),
    ]:
        ns[name] = module.Symbol(name, **kw)
    return ns


def outcome(module, source):
    try:
        return module.srepr(eval(source, names(module)))
    except Exception as error:  # noqa: BLE001 - compare the error
        return f"ERR {type(error).__name__}"


@pytest.mark.parametrize(
    "source",
    [
        "integrate(tan(((pi + x)*(Float('2.0e+10', 30)/pi))), x)",
        "integrate(tan(((x - r)*(E*Rational(1, 2))*(Rational(1, 2) + Float('2.0e+10')))), x)",
        "integrate(tan((((Rational(1, 3) + r)/(-Rational(1, 2)))*((y)**(Integer(-1))*(x*Integer(12))*(y*Float('2.0e+10', 5))))), x)",
        "integrate(tan(((x - o)*besseli(Float('3.14159', 60), Rational(-1, 2)))), x)",
        "integrate(tan((gamma(Float('-2.5'))*E*(x + Integer(1)))), x)",
        "integrate(tan(Float('2.5')*x), x)",
        "integrate(tan(Float('2.5')*x + 1), x)",
        "heurisch(tan(Float('0.5')*x + y), x)",
        "heurisch(x*sin(Float('1.5')*x), x)",
        "heurisch(exp(Float('0.5')*x)*cos(x), x)",
        "integrate(asec((((x*Rational(2, 3)) + (Float('0.1') + Rational(-1, 2)))*((p - Integer(10)) + p))), x)",
        "heurisch(asec((((x*Rational(2, 3)) + (Float('0.1') + Rational(-1, 2)))*((p - Integer(10)) + p))), x)",
        "heurisch(asec(x*(p + Float('0.5'))), x)",
        # heurisch's lcm over the Float denominators raises
        # PolynomialDivisionFailed (bela used to time out here).
        "integrate(asec((((p/Integer(5)) + (x*Integer(1)*x))*((Float('0.5') + Float('-0.0', 30))*cos(Integer(1))))), x)",
        "heurisch(asec((p/5 + x**2)*Float('0.5')*cos(1)), x)",
    ],
)
def test_term_set_order(source, sympy_reference):
    expected = expected_outcome(sympy_reference, source, lambda: outcome(sympy, source))
    actual = outcome(sympy_bela, source)
    integral = plain_integral(source, names(sympy_bela))
    if integral:
        # `integrate` makes the Floats exact before it comes to heurisch.
        f, x = integral
        if "Float('2.0e+10', 5)" in source and actual != expected:
            # 5 digits, and arguments past 1e11: only exact values decide.
            f = with_exact_numbers(f)
            actual, expected = (
                sympy_bela.srepr(with_exact_numbers(sympy_bela.sympify(e)))
                for e in (actual, expected)
            )
        assert_same_or_as_good(f, x, actual, expected)
    else:
        assert actual == expected
