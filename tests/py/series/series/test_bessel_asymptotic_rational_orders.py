"""Bessel asymptotic coefficients use Rational(), not symbolic division."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from module_namespace import public


@pytest.mark.parametrize("family", ["besseli", "besselk"])
@pytest.mark.parametrize(
    "order",
    [
        "x",
        "p",
        "pi",
        "I",
        'Float("1.1")',
        'Float("1.1",5)',
        "Rational(2,3)",
        "Rational(1,2)",
        "0",
        "1",
    ],
)
@pytest.mark.parametrize("point", ["oo", "-oo"])
def test_bessel_asymptotic_order(family, order, point, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), p=module.Symbol("p", positive=True))
        try:
            return "ok", module.srepr(
                eval(f"{family}({order},x).series(x,{point},3)", ns)
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_bessel_asymptotic_order",
            family,
            order,
            point,
        ),
        lambda: run(sympy),
    )
    actual = run(sympy_bela)
    # docs/known-differences/bessel-asymptotic-series-have-wrong-signs.md
    expected = verified_sympy_bugs.replaced(
        ("test_bessel_asymptotic_order", family, order, point), expected, actual
    )
    assert actual == expected, (family, order, point)


@pytest.mark.parametrize(
    "source",
    [
        "series(x/besseli(x,x),x,oo,4)",
        "series(1/besseli(p,x),x,oo,6)",
        "series(x/besselk(x,x),x,oo,4)",
        "series(1/besselk(p,x),x,oo,6)",
        "limit(besseli(y,x**x),x,oo)",
        "limit(chebyshevt(besselk(pi,x)**x,x),x,-oo)",
        "series((besselk(tan(1),x)+1)*x,x,oo,4)",
        "assoc_legendre(1,1,besselk(x,-oo)).nseries(x,0,3)",
        "besselk(x,-1/x).nseries(x,0,3)",
        "series(besselk(r,x)**x,x,oo,3)",
        "series(Abs(exp(besseli(r,x))),x,oo,3)",
    ],
)
def test_bessel_asymptotic_order_callers(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            p=module.Symbol("p", positive=True),
            y=module.Symbol("y"),
            r=module.Symbol("r", real=True),
        )
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_bessel_asymptotic_order_callers",
            source,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, source
