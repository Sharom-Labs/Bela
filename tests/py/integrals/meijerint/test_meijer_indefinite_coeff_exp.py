"""_meijerint_indefinite_1 reads each G argument (and the power) with
_get_coeff_exp, whose powsimp joins (7/3)**(2*e) into (49/9)**e before
t = a*x**b is substituted into the augmented G: against SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    # fuzz findings (wave 3)
    "sin((Rational(7, 3)*x)**e)",
    "cos(((x - Float('-0.0', 60))*Rational(3, 4)**e)**4)",
    # neighbours
    "sin((2*x)**e)",
    "cos((Rational(2, 3)*x)**3)",
    "exp(-(Rational(5, 2)*x)**e)",
    "sin(Rational(7, 3)**y*x**y)",
    "besselj(1, (3*x)**e)",
]


@pytest.mark.parametrize("source", CASES)
@pytest.mark.parametrize("method", ["integrate", "meijerint_indefinite"])
def test_meijer_indefinite_coeff_exp(source, method, sympy_reference):
    def outcome(module):
        ns = public(module)
        ns.update(zip("xyz", module.symbols("x y z")))
        ns["e"] = module.Symbol("e", even=True)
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
        ("test_meijer_indefinite_coeff_exp", source, method),
        lambda: outcome(sympy),
    )
    assert outcome(sympy_bela) == expected
