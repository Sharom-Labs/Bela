"""With symbols `sqrtdenest` gives the same branch, or leaves the root."""

import pytest
from hypothesis import given
from hypothesis import strategies as st
from sympy_bela.sympy import I, Rational, Symbol, sqrt, sqrtdenest, symbols

x = symbols("x")
r = Symbol("r", real=True)
p = Symbol("p", positive=True)

rationals = st.fractions(min_value=-4, max_value=4, max_denominator=5)


@pytest.mark.parametrize(
    "nested",
    [
        lambda z: sqrt(z - sqrt(z**2 - 1)),
        lambda z: sqrt(z + sqrt(z**2 - 1)),
        lambda z: sqrt(2 * z - 2 * sqrt(z**2 - 1)),
        lambda z: sqrt(3 * z + sqrt(9 * z**2 - 4)),
        lambda z: sqrt(1 + z * sqrt(z**2 + 1) / z),
    ],
)
@given(re=rationals, im=rationals)
def test_the_branch_stays(nested, re, im):
    re, im = Rational(re), Rational(im)
    for symbol, value in ((x, re + I * im), (r, re)):
        if value == 0:
            continue
        given = nested(symbol)
        found = sqrtdenest(given)
        assert abs((found.subs(symbol, value) - given.subs(symbol, value)).n()) < 1e-9


def test_it_denests_where_the_signs_are_known():
    # p + 1 >= 1
    found = sqrtdenest(sqrt(p + 1 - sqrt((p + 1) ** 2 - 1)))
    assert found == sqrt(2) * sqrt(p + 2) / 2 - sqrt(2) * sqrt(p) / 2
