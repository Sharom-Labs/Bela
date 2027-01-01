"""`integrate(..., bela={"effort": "max"})`."""

import pytest
from sympy_bela.sympy import Integral, Symbol, exp, integrate, log, sin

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
