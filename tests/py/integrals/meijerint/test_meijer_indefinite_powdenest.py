"""_meijerint_indefinite_1 combines each term as powdenest(fac_*r, polar=True):
the polar phases of the coefficient (exp_polar(I*pi/3), gamma(exp_polar(I*pi)/3))
reduce as SymPy's polar powdenest does, so the unpolarified antiderivative keeps
SymPy's exp(I*pi/3) (not the equal -exp(-2*I*pi/3)), I**(1/3) -> exp(I*pi/6),
polar_lift(nan) arguments and the same signs: against SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from integral_answers import assert_same_or_as_good
from module_namespace import public

CASES = [
    # fuzz findings (wave 3)
    "x**Rational(1,3)*(x + pi)",
    "(z*x**2 - 2)**Rational(1,3)",
    "((x - y)*(I*y))**Rational(1,3)",
    "(x**k - Float('2.0e+10', 30)**Rational(3,2))**Rational(3,4)",
    "binomial(x - oo, y)",
    "binomial(x - oo + r, y + e) + pi",
    "assoc_legendre(r**4 + x/10 + oo, 1, 7/r)",
    "cos((k - x)*lowergamma(p, -1))",
    "sqrt((x - o*y)/(cos(4)/acos(k)))",
    # neighbours
    "x**Rational(2,3)*(x + pi)",
    "x**Rational(1,3)*(x - 2)",
    "(x**2 - 2)**Rational(1,3)",
    "(z*x**2 - 3)**Rational(2,3)",
    "(z*x**3 + 5)**Rational(1,4)",
    "(I*x - 1)**Rational(1,3)",
    "sqrt(x)*(x - pi)",
]


@pytest.mark.parametrize("source", CASES)
@pytest.mark.parametrize("method", ["integrate", "meijerint_indefinite"])
def test_meijer_indefinite_polar_powdenest(source, method, sympy_reference):
    def namespace(module):
        ns = public(module)
        ns.update(zip("xyz", module.symbols("x y z")))
        ns["p"] = module.Symbol("p", positive=True)
        ns["r"] = module.Symbol("r", real=True)
        ns["k"] = module.Symbol("k", integer=True)
        ns["e"] = module.Symbol("e", even=True)
        ns["o"] = module.Symbol("o", odd=True)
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
        ("test_meijer_indefinite_polar_powdenest", source, method),
        lambda: outcome(sympy),
    )
    expected = verified_sympy_bugs.corrected(
        ("test_meijer_indefinite_polar_powdenest", source, method), expected
    )
    actual = outcome(sympy_bela)
    integral = None
    if method == "integrate" and actual[0] == "ok":
        ns = namespace(sympy_bela)
        integral = eval(source, ns), ns["x"]
    expected = verified_sympy_bugs.replaced(
        ("test_meijer_indefinite_polar_powdenest", source, method),
        expected,
        actual,
        integral,
    )
    if integral is not None:
        assert_same_or_as_good(*integral, actual, expected)
    else:
        assert actual == expected
