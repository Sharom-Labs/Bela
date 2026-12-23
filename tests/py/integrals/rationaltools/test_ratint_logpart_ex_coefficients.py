"""ratint_logpart rebuilds each h as Poly(dict(zip(h.monoms(), coeffs)), x):
the domain is constructed from the coefficients as they are, so an EX
coefficient keeps its product form (_t*(2*z + 2*sqrt(2))) and the log
arguments read log(x - sqrt(...)*(2*z + 2*sqrt(2))): against SymPy."""

import importlib
import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good
from module_namespace import public

CASES = [
    # fuzz findings (wave 3)
    "log(z + c)/sin(3*y**2)/(cos(Rational(7, 3))/y + (z - 1)*q*x**2 + y**2)",
    "-besseli(p, p*z)/(k*r*m + sqrt(18446744073709551617) + x**2 + z + Rational(2, 3))",
    "(2*c - 2*y + Rational(1, 2))/(z**Rational(7, 3) + x**-2 + x/r)",
    # neighbours
    "1/(x**2 + z + sqrt(2))",
    "1/(x**2 + z*sin(1) + 1)",
    "x/(x**2 + y + sqrt(3))",
    "1/(x**2 - z - sqrt(5)*y)",
    "1/(x**3 + z + sqrt(2))",
]


@pytest.mark.parametrize("source", CASES)
def test_ratint_logpart_ex_coefficients(source, sympy_reference):
    def namespace(module):
        ns = public(module)
        ns.update(zip("xyz", module.symbols("x y z")))
        ns["p"] = module.Symbol("p", positive=True)
        ns["r"] = module.Symbol("r", real=True)
        ns["k"] = module.Symbol("k", integer=True)
        ns["m"] = module.Symbol("m", integer=True, nonnegative=True)
        ns["q"] = module.Symbol("q", rational=True)
        ns["c"] = module.Symbol("c", complex=True, finite=True)
        return ns

    def outcome(module):
        ns = namespace(module)
        try:
            text = module.srepr(module.integrate(eval(source, ns), ns["x"]))
            return "ok", re.sub(r"dummy_index=\d+", "dummy_index=N", text)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        ("test_ratint_logpart_ex_coefficients", source),
        lambda: outcome(sympy),
    )
    ns = namespace(sympy_bela)
    assert_same_or_as_good(eval(source, ns), ns["x"], outcome(sympy_bela), expected)


def test_ratint_logpart_poly():
    def outcome(module):
        rt = importlib.import_module(module.__name__ + ".integrals.rationaltools")
        x, z = module.symbols("x z")
        t = module.Symbol("t")
        f, g = module.Poly(1, x), module.Poly(x**2 + z + module.sqrt(2), x)
        return [
            (repr(h), repr(q), module.srepr(h.as_expr()))
            for h, q in rt.ratint_logpart(f, g, x, t)
        ]

    assert outcome(sympy_bela) == outcome(sympy)
