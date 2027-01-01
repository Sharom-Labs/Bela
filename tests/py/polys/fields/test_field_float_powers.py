"""``FracField.from_expr`` maps ``b**e`` to a power of a generator
``b**eg`` when ``Mod(e, eg) == 0``, with ``int(e/eg)`` as the exponent:
Float exponents qualify (``y**-2.5`` is ``(y**2.5)**-1``), as in Risch's
``residue_reduce`` over ``ZZ(y**2.5)``."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome


def outcome(module, source):
    ns = public(module)
    ns["risch_integrate"] = __import__(
        module.__name__ + ".integrals.risch", fromlist=["x"]
    ).risch_integrate
    for name, kw in [
        ("x", {}),
        ("y", {}),
        ("k", {"integer": True}),
        ("p", {"positive": True}),
    ]:
        ns[name] = module.Symbol(name, **kw)
    try:
        return module.srepr(eval(source, ns))
    except Exception as error:  # noqa: BLE001 - compare the error
        return f"ERR {type(error).__name__}"


# Bela says that an integral is not elementary only with a proof, and has none for
# Float exponents.
WITHOUT_PROOF = {
    "risch_integrate(1/(log(x)*y**Float('1.5')), x)",
    "risch_integrate(y**Float('0.5')/(log(x)*y**Float('2.5')), x)",
    "risch_integrate(1/(log(x)*y**Float('2.5')) + 1/(x*y**Float('5.0')), x)",
}


@pytest.mark.parametrize(
    "source",
    [
        "integrate(((Integer(2)/log((Rational(3, 4) + x)))*(cos(y)*(-(k)**(Float('-2.5'))))), x)",
        "integrate(1/(log(x)*y**Float('2.5')), x)",
        "integrate(1/(log(x)*p**Float('2.5')), x)",
        "risch_integrate(1/(log(x)*y**Float('1.5')), x)",
        "risch_integrate(y**Float('0.5')/(log(x)*y**Float('2.5')), x)",
        "risch_integrate(1/(log(x)*y**Float('2.5')) + 1/(x*y**Float('5.0')), x)",
        "risch_integrate(1/(log(x)*y**Rational(5, 2)), x)",
    ],
)
def test_float_power_generators(source, sympy_reference):
    expected = expected_outcome(sympy_reference, source, lambda: outcome(sympy, source))
    if source in WITHOUT_PROOF:
        assert expected.startswith("NonElementaryIntegral(")
        expected = expected.removeprefix("NonElementary")
    assert outcome(sympy_bela, source) == expected
