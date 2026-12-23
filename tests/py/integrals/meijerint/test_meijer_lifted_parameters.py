"""_rewrite_single substitutes every matched Wild as
unpolarify(polarify(to, lift=True), exponents_only=True), so a Bessel or
expint order carries its polar lifts into the G parameters
(FallingFactorial(polar_lift(y + 1/2), r*exp_polar(I*pi)), and
Abs(log(z/n)) becomes Abs(log(n) - log(z))): against SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from integral_answers import assert_same_or_as_good
from module_namespace import public

CASES = [
    # fuzz findings (wave 3)
    "bessely(ff(Rational(1, 2) + y, -r), x)",
    "bessely(Abs(log(z/n)), y*(2*x + E)/3)",
    # neighbours
    "besselj(y + 1, x)",
    "besselj(-y, 2*x)",
    "besseli(ff(y, 2), x)",
    "besselk(log(z), x)",
    "bessely(Abs(z), x)",
    "expint(y - 1, x)",
    "expint(-r, 3*x)",
]


@pytest.mark.parametrize("source", CASES)
@pytest.mark.parametrize("method", ["integrate", "meijerint_indefinite"])
def test_meijer_lifted_parameters(source, method, sympy_reference):
    def namespace(module):
        ns = public(module)
        ns.update(zip("xyz", module.symbols("x y z")))
        ns["n"] = module.Symbol("n", negative=True)
        ns["r"] = module.Symbol("r", real=True)
        return ns

    def outcome(module):
        ns = namespace(module)
        try:
            f = eval(source, ns)
            function = (
                module.integrate
                if method == "integrate"
                else importlib.import_module(
                    module.__name__ + ".integrals.meijerint"
                ).meijerint_indefinite
            )
            return "ok", module.srepr(function(f, ns["x"]))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        ("test_meijer_lifted_parameters", source, method),
        lambda: outcome(sympy),
    )
    actual = outcome(sympy_bela)
    # Verified SymPy bugs bela fixes (docs/known-differences-index.md, bug 8).
    expected = verified_sympy_bugs.replaced(
        ("test_meijer_lifted_parameters", source, method), expected, actual
    )
    if method == "integrate":
        ns = namespace(sympy_bela)
        assert_same_or_as_good(eval(source, ns), ns["x"], actual, expected)
    else:
        assert actual == expected
