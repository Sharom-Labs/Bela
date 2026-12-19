"""heurisch's linear system over a fraction field such as ``RR(p)`` is
reduced by ``DomainMatrix.rref``: sparse Gauss-Jordan (``sdm_irref``),
eliminating the non-reduced pivots in CPython's set order, so inexact
coefficients round and normalize as in SymPy; an overflowing
fraction-field operation still raises ``OverflowError``."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome


def outcome(module, source):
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
    try:
        return module.srepr(eval(source, ns))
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
    assert outcome(sympy_bela, source) == expected
