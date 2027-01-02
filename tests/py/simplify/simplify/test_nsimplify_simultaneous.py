"""Float rationalization uses symbolic simultaneous-substitution stages."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CHEBYSHEV_AT_ZERO = 'limit(chebyshevt(Float("3.14159"), -x), x, 0)'
CHEBYSHEV_AT_NEGATIVE_INFINITY = 'limit(chebyshevt(Float("3.14159"),x),x,-oo)'


def assert_principal_value(actual, expected):
    error = abs(actual.evalf(30) - expected.evalf(30))
    assert error < sympy_bela.Rational(1, 10**22)


@pytest.mark.parametrize(
    "family", ["chebyshevt", "chebyshevu", "hermite", "hermite_prob", "legendre"]
)
@pytest.mark.parametrize("argument", [0, 1, -1])
@pytest.mark.parametrize("rational", [None, True])
def test_rationalization_evaluates_through_symbolic_order(family, argument, rational):
    def run(module):
        x = module.Symbol("x")
        expr = x * getattr(module, family)(module.Float("0.1"), argument)
        return module.nsimplify(expr, rational=rational)

    got = run(sympy_bela)
    if family == "chebyshevt" and argument == -1:
        # T_(1/10)(-1) = cos(pi/10), not (-1)**(1/10).
        x = sympy_bela.Symbol("x")
        assert not got.atoms(sympy_bela.Float)
        assert_principal_value(got.subs(x, 1), sympy_bela.cos(sympy_bela.pi / 10))
    elif argument == -1:
        # (-1)**n reflects a polynomial only. H_(1/10)(-1) is real, and
        # U_(1/10) and P_(1/10) are unbounded at -1.
        x = sympy_bela.Symbol("x")
        assert got == x * getattr(sympy_bela, family)(sympy_bela.Rational(1, 10), -1)
    elif family == "hermite_prob" and argument == 0:
        # He_n(0) = 2**(n/2)*sqrt(pi)/gamma((1 - n)/2), which is -1 at n = 2:
        # SymPy has no power of 2.
        b = sympy_bela
        value = (
            b.Integer(2) ** b.Rational(1, 20)
            * b.sqrt(b.pi)
            / b.gamma(b.Rational(9, 20))
        )
        assert got == b.Symbol("x") * value
    else:
        assert sympy_bela.srepr(got) == sympy.srepr(run(sympy)), (
            family,
            argument,
            rational,
        )


@pytest.mark.parametrize(
    "source",
    [
        CHEBYSHEV_AT_ZERO,
        'limit(chebyshevt(Float("1e-20",30), 0)/x, x, 1, dir="+-")',
        'limit(hermite(Float("0.1",5), -1)/x, x, 0)',
        'nsimplify(x**hermite(Float("1e-20"),-1))',
        'limit(Mod(-1,(Float("0.1")+x)/sqrt(2)),x,-oo)',
        CHEBYSHEV_AT_NEGATIVE_INFINITY,
    ],
)
def test_float_rationalization_symbolic_stage(source):
    from module_namespace import public

    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        return eval(source, ns)

    got = run(sympy_bela)
    order = sympy_bela.Rational(314159, 100000)
    if source == CHEBYSHEV_AT_ZERO:
        # Continuity at zero gives cos(order*pi/2), without a reflection phase.
        assert_principal_value(got, sympy_bela.cos(order * sympy_bela.pi / 2))
    elif source == CHEBYSHEV_AT_NEGATIVE_INFINITY:
        # At x=-cosh(t), cos(order*(pi-I*t)) has real and imaginary
        # components tending to -infinity: order is in (3, 7/2).
        assert got.evalf(25) == -sympy_bela.oo - sympy_bela.oo * sympy_bela.I
    elif source.startswith("limit(hermite("):
        # H_(1/10)(-1) is about 0.5681, not a multiple of (-1)**(1/10).
        assert got == sympy_bela.oo
    elif source.startswith("nsimplify(x**hermite("):
        s = sympy_bela
        assert got == s.Symbol("x") ** s.hermite(s.Rational(1, 10**20), -1)
    else:
        assert sympy_bela.srepr(got) == sympy.srepr(run(sympy)), source
