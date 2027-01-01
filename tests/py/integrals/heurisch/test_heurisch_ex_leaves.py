"""heurisch's ``ring.from_expr(raw_numer)`` hands every leaf it does not
rebuild (not a sum, product, integer power above 1 or generator) to the
ground domain. Over ``EX`` that includes a power such as ``B**_x4`` whose
base is a second, unreplaced form of a term's base: it is a constant, not
a PolynomialError. A leaf whose ``is_zero`` is True (``beta(-5/6, -1)``)
is a zero ``EX`` coefficient, which ``ground_new`` drops, so it vanishes
with every product it divides."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import without_claims
from module_namespace import public
from reference_outcome import expected_outcome


def outcome(module, source):
    ns = public(module)
    ns["heurisch"] = __import__(
        module.__name__ + ".integrals.heurisch", fromlist=["x"]
    ).heurisch
    for name in "wqxyzn":
        ns[name] = module.Symbol(name)
    try:
        return without_claims(module.srepr(eval(source, ns)))
    except Exception as error:  # noqa: BLE001 - compare the error
        return f"ERR {type(error).__name__}"


@pytest.mark.parametrize(
    "source",
    [
        "integrate(((Integer(1) + w)*(Integer(1) - q))**acos(x), x)",
        "integrate(((Integer(1) + w)*(Integer(1) - q))**asin(x), x)",
        "integrate(((Integer(2) + w)*(Integer(1) + q))**atan(x), x)",
        "heurisch(((Integer(1) - ((w + Integer(1))*exp(I) - Integer(1))*exp(-I)/(w + Integer(1)))*(w + Integer(1)))**acos(x), x)",
        "heurisch(((Integer(1) - ((w + Integer(1))*exp(Integer(2)) - Integer(1))*exp(Integer(-2))/(w + Integer(1)))*(w + Integer(1)))**acos(x), x)",
        "heurisch(((Integer(1) - ((w + Integer(1))*Integer(3) - Integer(1))/Integer(3)/(w + Integer(1)))*(w + Integer(1)))**acos(x), x)",
    ],
)
def test_opaque_power_leaves_are_ex_constants(source, sympy_reference):
    expected = expected_outcome(sympy_reference, source, lambda: outcome(sympy, source))
    assert outcome(sympy_bela, source) == expected


@pytest.mark.parametrize(
    "source",
    [
        "integrate(besselj(exp(-E/2), (4*q + x)*(z**n + beta(Rational(-5, 6), -1))*uppergamma(5*n, 10/z)), x)",
        "heurisch(besselj(exp(-E/2), (4*q + x)*(z**n + beta(Rational(-5, 6), -1))*uppergamma(5*n, 10/z)), x)",
        "heurisch(besselj(Rational(1, 2), (x + q)*(z + beta(Rational(-5, 6), -1))), x)",
        "heurisch(x*exp(x*(y + beta(Rational(-5, 6), -1))), x)",
        "heurisch(sin(x*(exp(E/2) + beta(Rational(-5, 6), -1)*y)), x)",
    ],
)
def test_zero_ex_leaves_vanish(source, sympy_reference):
    expected = expected_outcome(sympy_reference, source, lambda: outcome(sympy, source))
    assert outcome(sympy_bela, source) == expected


def test_exponential_rate_of_unknown_size_keeps_the_zero_case():
    # beta(-5/6, -1) evaluates to a rounded oo, which doesn't prove that the
    # rate is nonzero (SymPy assumes it).
    x = sympy_bela.Symbol("x")
    rate = sympy_bela.exp(sympy_bela.E) + sympy_bela.beta(sympy_bela.Rational(-5, 6), -1)
    result = sympy_bela.integrate(x * sympy_bela.exp(x * rate), x)
    assert isinstance(result, sympy_bela.Piecewise)
    assert result.args[-1] == (x**2 / 2, True)
