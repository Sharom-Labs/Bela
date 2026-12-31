"""``RootSum._rational_case``: a rational function summed over symbolic
roots ``r0, r1, ...``, its coefficients in ``QQ[roots]`` symmetrized and
evaluated with Viete's formulas, then factored. With inexact coefficients
this succeeds where an inverse modulo the polynomial would fail to divide
(Risch's ``residue_reduce_derivation`` over ``RR``)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import is_antiderivative, plain_integral
from module_namespace import public
from reference_outcome import expected_outcome


def names(module):
    ns = public(module)
    ns["risch_integrate"] = __import__(
        module.__name__ + ".integrals.risch", fromlist=["x"]
    ).risch_integrate
    for name, kw in [
        ("x", {}),
        ("y", {}),
        ("z", {}),
        ("a", {}),
        ("b", {}),
        ("r", {"real": True}),
    ]:
        ns[name] = module.Symbol(name, **kw)
    return ns


def outcome(module, source):
    try:
        return str(eval(source, names(module)))
    except Exception as error:  # noqa: BLE001 - compare the error
        return f"ERR {type(error).__name__}"


@pytest.mark.parametrize(
    "source",
    [
        "integrate(((r)**((Float('3.14159') - y))/(sin(x)*I*(y/Integer(1)))), x)",
        "risch_integrate(r**(Float('0.5') - y)/(y*sin(x)), x)",
        "RootSum(x**3 + x + 1, Lambda(z, z/(z**2 + 2)))",
        "RootSum(x**3 + a*x + 1, Lambda(z, 1/(z + b)))",
        "RootSum(x**2 + Float('0.5')*x + 1, Lambda(z, 1/(z + 1)))",
        "RootSum(x**2 + Float('0.5')*y*x + 3, Lambda(z, z**2/(z + y)))",
        "RootSum(x**4 - 2, Lambda(z, z/(z + 1)))",
        "RootSum(x**3 - y, Lambda(z, (z + 1)/(z**2 + y)))",
        "RootSum(x**2 + 1, Lambda(z, z/(x - z)), x)",
        "integrate(1/(x**3 + x + 1), x)",
    ],
)
def test_rational_case(source, sympy_reference):
    expected = expected_outcome(sympy_reference, source, lambda: outcome(sympy, source))
    actual = outcome(sympy_bela, source)
    if source.startswith("integrate("):  # the form of the answer is free
        f, x = plain_integral(source, names(sympy_bela))
        assert is_antiderivative(f, x, sympy_bela.integrate(f, x))
    else:
        assert actual == expected
