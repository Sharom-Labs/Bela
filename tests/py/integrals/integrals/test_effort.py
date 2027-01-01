"""`integrate(..., bela={"effort": "max"})`."""

import pytest
from sympy_bela.sympy import (
    I,
    Integral,
    Rational,
    Symbol,
    exp,
    integrate,
    log,
    sin,
    sqrt,
    symbols,
)

x = Symbol("x")
MAX = {"effort": "max"}


@pytest.mark.parametrize(
    "arguments",
    [
        (x * exp(x), x),
        (1 / (x**2 + 2), x),
        (exp(-(x**2)), (x, 0, 1)),
        (sin(x) * x, (x, 0, 1), x),
    ],
)
def test_an_answer_of_the_plain_call_stays(arguments):
    plain = integrate(*arguments)
    assert integrate(*arguments, bela=MAX) == plain
    assert integrate(*arguments, bela={}) == plain
    assert arguments[0].integrate(*arguments[1:], bela=MAX) == plain


@pytest.mark.slow
def test_an_integral_without_an_answer_stays():
    f = exp(sin(x)) * log(x)
    assert integrate(f, x, bela=MAX) == Integral(f, x)


@pytest.mark.slow
def test_an_integral_that_only_the_highest_effort_solves():
    # The example in docs/differences-from-sympy.md.
    c, e = symbols("c e")
    f = sqrt(e * x) / ((x + c) * (x**2 + 1) ** Rational(3, 2))
    plain = integrate(f, x)
    assert plain == Integral(f, x)
    found = integrate(f, x, bela=MAX)
    assert not found.has(Integral)
    step = Rational(1, 10**8)
    for values in ({c: 2, e: 3}, {c: -1 + I, e: -2}):
        value = found.subs(values)
        for point in (Rational(1, 3), Rational(-7, 5)):
            rise = value.subs(x, point + step) - value.subs(x, point - step)
            slope = (rise / (2 * step)).evalf(20, maxn=300)
            expected = f.subs(values).subs(x, point).evalf(20)
            assert abs(complex(slope - expected)) < 1e-12


@pytest.mark.parametrize("options", [{"effort": "high"}, {"effort": 3}, {"steps": 2}])
def test_other_options_are_errors(options):
    with pytest.raises(ValueError, match="bela"):
        integrate(x, x, bela=options)
    with pytest.raises(ValueError, match="bela"):
        Integral(x, x).doit(bela=options)


def test_options_must_be_a_mapping():
    with pytest.raises(TypeError, match="mapping"):
        integrate(x, x, bela="max")
    with pytest.raises(TypeError, match="mapping"):
        Integral(x, x).doit(bela="max")


def test_doit_has_the_option_too():
    for options in (MAX, {}):
        assert Integral(x * exp(x), x).doit(bela=options) == (x - 1) * exp(x)
