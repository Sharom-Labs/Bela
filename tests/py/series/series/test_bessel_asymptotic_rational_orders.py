"""Bessel functions at infinity, with orders that are numbers or symbols."""

import mpmath
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from module_namespace import public


def check_expansion(family, order, point):
    """The error of three terms falls as x**-3, in comparison with mpmath."""
    M = sympy_bela
    x, p = M.Symbol("x"), M.Symbol("p", positive=True)
    nu = eval(order, public(M) | {"p": p})
    found = getattr(M, family)(nu, x).series(x, M.oo if point == "oo" else -M.oo, 3)
    found = found.replace(lambda e: isinstance(e, M.Order), lambda e: M.S.Zero)
    with mpmath.workdps(30):
        if nu.is_Float:
            exact = M.Rational(nu)
            number = mpmath.mpf(int(exact.p)) / int(exact.q)
        else:
            number = {"p": mpmath.mpf("1.3"), "pi": +mpmath.pi, "I": mpmath.j}[order]
        errors = []
        for size in (80, 160):
            at = size if point == "oo" else -size
            value = found.subs(p, M.Rational(13, 10)).subs(x, at).evalf(25)
            value = mpmath.mpc(*(str(part) for part in value.as_real_imag()))
            errors.append(abs(value / getattr(mpmath, family)(number, at) - 1))
    assert errors[0] < 2e-5
    assert errors[1] < errors[0] / 7


def test_reflected_besseli_does_not_round_a_low_precision_orders_phase():
    s = sympy_bela
    x = s.Symbol("x")
    nu = s.Float("1.1", 5)
    exact = s.Rational(nu)
    series = s.besseli(nu, x).series(x, -s.oo, 3).removeO()
    with mpmath.workdps(45):
        reference = mpmath.besseli(mpmath.mpf(int(exact.p)) / int(exact.q), -200)
        actual = complex(series.subs(x, -200).evalf(35))
        assert abs(actual / reference - 1) < 5e-7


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
    if (family, order, point) == ("besseli", "I", "-oo"):
        assert expected == ("err", "NotImplementedError")
        check_expansion(family, order, point)
        return
    if expected == ("err", "TypeError"):
        # SymPy wants a number for the order.
        if order == "x":
            assert actual == ("err", "NotImplementedError")
        else:
            check_expansion(family, order, point)
        return
    if order.startswith("Float") and (family == "besseli" or point == "oo"):
        check_expansion(family, order, point)
        return
    # docs/known-differences/bessel-asymptotic-series-have-wrong-signs.md
    expected = verified_sympy_bugs.replaced(
        ("test_bessel_asymptotic_order", family, order, point), expected, actual
    )
    assert actual == expected, (family, order, point)


# SymPy wants a number for the order, and raises a TypeError. I(y, t) grows with t
# for every y, and the power besselk(pi, x)**x falls to 0, where T(0, x) = 1. The
# expansions with an error are refused, such as for an order with x.
SYMBOLIC_ORDERS = {
    "series(x/besseli(x,x),x,oo,4)": ("err", "NotImplementedError"),
    "series(x/besselk(x,x),x,oo,4)": ("err", "NotImplementedError"),
    "series(1/besselk(p,x),x,oo,6)": ("err", "PoleError"),
    "limit(besseli(y,x**x),x,oo)": ("ok", "oo"),
    "limit(chebyshevt(besselk(pi,x)**x,x),x,-oo)": ("ok", "Integer(1)"),
    "series((besselk(tan(1),x)+1)*x,x,oo,4)": ("err", "PoleError"),
    "assoc_legendre(1,1,besselk(x,-oo)).nseries(x,0,3)": ("err", "NotImplementedError"),
    "besselk(x,-1/x).nseries(x,0,3)": ("err", "NotImplementedError"),
    "series(besselk(r,x)**x,x,oo,3)": ("err", "PoleError"),
    "series(Abs(exp(besseli(r,x))),x,oo,3)": ("err", "NotImplementedError"),
}


@pytest.mark.parametrize(
    "source",
    [
        "series(x/besseli(x,x),x,oo,4)",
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
    if source in SYMBOLIC_ORDERS:
        assert expected == ("err", "TypeError")
        expected = SYMBOLIC_ORDERS[source]
    assert run(sympy_bela) == expected, source


@pytest.mark.parametrize("composed", [False, True])
def test_inverse_besseli_is_smaller_than_every_power(composed):
    s = sympy_bela
    x, p = s.symbols("x p", positive=True)
    arg = 2 * x + 1 if composed else x
    found = (1 / s.besseli(p, arg)).series(x, s.oo, 6)
    assert found.removeO() == 0
    assert found.getO().contains(x**-6)


def test_inverse_besseli_after_cancelling_the_exponential():
    s = sympy_bela
    x, p = s.symbols("x p", positive=True)
    found = (s.exp(x) / s.besseli(p, x)).series(x, s.oo, 2)
    normalized = s.expand(found.removeO() / s.sqrt(2 * s.pi * x))
    assert normalized.coeff(x, 0) == 1
    assert s.expand(normalized.coeff(x, -1) - (4 * p**2 - 1) / 8) == 0


@pytest.mark.parametrize("terms", [2, 3, 4])
@pytest.mark.parametrize("power", [1, 2])
@pytest.mark.parametrize("order", [0, 1])
def test_every_term_of_an_inverse_besseli_is_right(order, power, terms):
    # exp(-x)*I_v(x)*sqrt(2*pi*x) = sum (-1)**k*a_k(v)/x**k (DLMF 10.40.1).
    s = sympy_bela
    x, h = s.symbols("x h", positive=True)
    v = 4 * s.Integer(order) ** 2
    base = sum(
        (-1) ** k * s.prod([v - (2 * j + 1) ** 2 for j in range(k)]) / (s.factorial(k) * 8**k) * h**k
        for k in range(7)
    )
    inverse = s.Poly(s.series(base**-power, h, 0, 7).removeO(), h)
    found = (s.exp(power * x) / s.besseli(order, x) ** power).series(x, s.oo, terms)
    half = s.Rational(power, 2)
    expected = sum(
        (2 * s.pi) ** half * inverse.coeff_monomial(h**k) * x ** (half - k)
        for k in range(7)
        if k - half < terms
    )
    assert s.simplify(found.removeO() - expected) == 0
