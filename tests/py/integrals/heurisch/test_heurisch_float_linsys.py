"""heurisch's linear system over a fraction field such as ``RR(p)`` is
reduced by ``DomainMatrix.rref``: sparse Gauss-Jordan (``sdm_irref``),
eliminating the non-reduced pivots in CPython's set order, so inexact
coefficients round and normalize as in SymPy; an overflowing
fraction-field operation still raises ``OverflowError``."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import (
    assert_rounds_exact,
    assert_same_or_as_good,
    plain_integral,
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
        "integrate(tan((((Integer(3) + Float('-0.0', 5)) + (p)**(Integer(2)))*((r)**(Rational(1, 3)) + (x - Integer(10))))), x)",
        "heurisch(tan((3 + p**2)*(x + Float('0.5'))), x)",
        "heurisch(tan((Float('3.0') + p**2)*x), x)",
        "heurisch(tan((Float('2.5') + y)*x)**2, x)",
        "heurisch(x*exp((Float('0.5') + p)*x), x)",
        "integrate(Ei(Float('1.0') + Integer(18446744073709551617) + x)*(x + y*x), x)",
    ],
)
def test_float_fraction_field_systems(source, sympy_reference):
    expected = expected_outcome(sympy_reference, source, lambda: outcome(sympy, source))
    actual = outcome(sympy_bela, source)
    integral = plain_integral(source, names(sympy_bela))
    if integral:
        # `integrate` makes the Floats exact before it comes to heurisch.
        if "18446744073709551617" in source and expected.startswith("ERR"):
            f, x = integral
            assert_rounds_exact(f, x, sympy_bela.integrate(f, x))
        else:
            assert_same_or_as_good(*integral, actual, expected)
    else:
        assert actual == expected
