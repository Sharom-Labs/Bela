"""meijerint_indefinite's hyperbolic rewrite: when ``f`` has a
HyperbolicFunction, the integral of ``_rewrite_hyperbolics_as_exp(f)``
(recursively, so SymPy's recursive Mellin transform takes the rewritten
integrand whole: a term that isn't a product of two table functions,
``exp(x**2 + 1)``, ``exp(2*x)``, fails the rewrite)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from integral_answers import assert_same_or_as_good
from module_namespace import public
from reference_outcome import expected_outcome


def namespace(module):
    ns = public(module)
    ns.update(
        x=module.Symbol("x"),
        a=module.Symbol("a"),
        q=module.Symbol("q", rational=True),
        y=module.Symbol("y"),
        meijerint_indefinite=__import__(
            module.__name__ + ".integrals.meijerint", fromlist=["meijerint_indefinite"]
        ).meijerint_indefinite,
    )
    return ns


def outcome(module, source):
    try:
        return module.srepr(eval(source, namespace(module)))
    except Exception as error:  # noqa: BLE001 - compare the error
        return f"ERR {type(error).__name__}"


@pytest.mark.parametrize(
    "source",
    [
        "meijerint_indefinite(sinh(2*q - 7/x), x)",
        "meijerint_indefinite(exp(x)*sinh(x), x)",
        "meijerint_indefinite(sinh(x)*cosh(x), x)",
        "meijerint_indefinite(cosh(x)**2, x)",
        "meijerint_indefinite(exp(x)*sinh(x + 1), x)",
        "meijerint_indefinite(cosh(x)*exp(-x*a), x)",
        "meijerint_indefinite(sinh(x)/x, x)",
        "meijerint_indefinite(x*sinh(x), x)",
        "integrate(cos((1 + x**2)*(-1)**Rational(-1, 2)), x)",
        "integrate(sinh(2*q - 7/x), x)",
        "integrate(sinh((x - y)/x), x)",
        "integrate(cosh(pi*y + Symbol('r', real=True)/x), x)",
        # every HyperbolicFunction is rewritten (tanh, coth, sech, csch too),
        # and the recursive result is collect(factor_terms(rv), rv.atoms(exp))
        "integrate((sech(y) + x**2)**Rational(1, 3), x)",
        "meijerint_indefinite((csch(y) + x**2)**Rational(1, 3), x)",
        "meijerint_indefinite((tanh(y) - x**2)**Rational(1, 2), x)",
        "integrate(besseli(acsc(polylog(2, 5)), x + 4 + pi + coth(Symbol('k', integer=True))), x)",
        "integrate(besselj(2, x + coth(y)), x)",
        "integrate(exp(-x)*sech(y)*x, x)",
    ],
)
def test_same_as_sympy(source, sympy_reference):
    expected = expected_outcome(sympy_reference, source, lambda: outcome(sympy, source))
    actual = outcome(sympy_bela, source)
    expected = verified_sympy_bugs.replaced(
        ("test_meijer_hyperbolic_terms", source), expected, actual
    )
    if source.startswith("integrate("):
        ns = namespace(sympy_bela)
        integrand = eval(source[len("integrate(") : -len(", x)")], ns)
        assert_same_or_as_good(integrand, ns["x"], actual, expected)
    else:
        assert actual == expected
