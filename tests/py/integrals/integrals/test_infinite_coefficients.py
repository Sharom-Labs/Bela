"""Integrands with infinite exponents or coefficients take SymPy's paths
through pattern matching, the Meijer-G table and heurisch."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from nan_sort_adoptions import INTEGRAL_EXPECTATIONS, NAN_COEFFICIENT_INTEGRALS
from reference_outcome import expected_outcome


HELD_BINOMIAL = "integrate(besselk(0,binomial(-1,x)*x),x)"


def outcome(module, source):
    ns = public(module)
    ns.update(x=module.Symbol("x"))
    ns.update(
        heurisch=__import__(
            module.__name__ + ".integrals.heurisch", fromlist=["heurisch"]
        ).heurisch
    )
    ns.update(
        meijerint_indefinite=__import__(
            module.__name__ + ".integrals.meijerint", fromlist=["meijerint_indefinite"]
        ).meijerint_indefinite
    )
    try:
        return module.srepr(eval(source, ns))
    except Exception as error:  # noqa: BLE001 - compare the error
        return f"ERR {type(error).__name__}"


@pytest.mark.parametrize(
    "source",
    [
        # manualintegrate's special-function patterns must not match x**oo.
        "manualintegrate(exp(x**-oo),x)",
        "manualintegrate(exp(x**oo),x)",
        "manualintegrate(sin(x**-oo),x)",
        "manualintegrate((x**oo)**Rational(-1,2),x)",
        "manualintegrate(Abs(x**-oo),x)",
        "integrate((x**oo)**Rational(-1,2),x)",
        "integrate(Abs(x**-oo),x)",
        "integrate(x/(Abs(x)+x**-oo),x)",
        "integrate((x*x+exp(tan(-2)))*sin(x**oo),x)",
        "integrate(sin(x**oo)*x,x)",
        # A Meijer-G table formula whose matched values are infinite is skipped.
        "integrate(exp(x**-oo),x)",
        "integrate(exp(x**oo),x)",
        "integrate(sin(x**-oo),x)",
        "integrate(cos(x**oo),x)",
        "integrate(besselj(1,x**oo),x)",
        "integrate(exp(x*zoo),x)",
        "integrate(log(x**oo),x)",
        # The native single-function rules drop terms with infinite parameters.
        "integrate(besseli(0,zoo*x),x)",
        HELD_BINOMIAL,
        "integrate(exp(zoo*x)*x,x)",
        "integrate(besselj(oo,x),x)",
        "integrate(besselk(oo,x),x)",
        "integrate(bessely(-oo,x),x)",
        "integrate(besselj(1,oo*x),x)",
        "integrate(sin(zoo*x)*x,x)",
        "integrate(erf(oo*x),x)",
        "meijerint_indefinite(besselj(oo,x),x)",
        "integrate(x*besseli(zoo,x),x)",
        # _split_mul expands power bases first.
        "integrate(((2*x-Float('2.5',30))*cos(-1))**((-oo)**2),x)",
        "integrate((2*x*cos(1))**oo,x)",
        "integrate((3*x)**oo,x)",
        "integrate((x/3)**oo,x)",
        "integrate((2*x+1)**-oo,x)",
        # manual_diff's constant-factor rule takes any Number, oo and nan too.
        "integrate(legendre(x,oo/Symbol('e',even=True)),x)",
        "integrate(legendre(x,oo/Symbol('y')),x)",
        "integrate(chebyshevt(x,zoo*Symbol('y')),x)",
        "manualintegrate(hermite(x,-oo/Symbol('y')),x)",
        # heurisch's ring.from_expr rejects infinite coefficients (PolynomialError).
        "heurisch(log(x*oo),x,hints=[])",
        "heurisch(exp(-oo*x**2),x,hints=[])",
        "heurisch(hermite(zoo,x),x,hints=[])",
        "heurisch(lowergamma(-oo,x),x,hints=[])",
        "heurisch(sin(x+oo),x,hints=[])",
        "heurisch(oo*exp(x),x,hints=[])",
        "integrate(log(x*oo),x)",
        "integrate(log(x/S(0)),x)",
        "integrate(1/(1+x*oo*x),x)",
        "integrate((x+1)**-oo*ff(x,2),x)",
        "integrate(lowergamma(-oo,x),x)",
        "integrate(assoc_legendre(1,1,x-oo),x)",
        "integrate(hermite(zoo,x),x)",
        "integrate(cos(x*x*zoo),x)",
        "integrate(exp(-oo*x**2),x)",
        "integrate(sin(x+oo),x)",
        "integrate(oo*exp(x),x)",
        "integrate(log(x*I*oo),x)",
        "integrate(1/(x**2-oo),x)",
    ],
)
def test_same_as_sympy(source, sympy_reference):
    if source == HELD_BINOMIAL:
        # At x = 1 the binomial is -1, so integration cannot replace it
        # with a pole. Check the held integrand, not the unstable reference.
        x = sympy_bela.Symbol("x")
        integrand = sympy_bela.besselk(0, x * sympy_bela.binomial(-1, x))
        assert integrand.subs(x, 1) == sympy_bela.besselk(0, -1)
        assert sympy_bela.integrate(integrand, x) == sympy_bela.Integral(integrand, x)
        return
    expected = expected_outcome(sympy_reference, source, lambda: outcome(sympy, source))
    if source in INTEGRAL_EXPECTATIONS:
        # Master #30344: keep each original input and pin its reviewed result.
        assert expected == "ERR TypeError"
        expected = INTEGRAL_EXPECTATIONS[source]
    elif source in NAN_COEFFICIENT_INTEGRALS:
        assert expected == "ERR TypeError"
        expected = NAN_COEFFICIENT_INTEGRALS[source]
    assert outcome(sympy_bela, source) == expected
