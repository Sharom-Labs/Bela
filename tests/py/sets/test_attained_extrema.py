"""The ends of an image belong to it exactly when some point has that value."""

import pytest

from sympy_bela.sympy import Interval, Lambda, Rational, S, Symbol, exp, imageset, oo, pi, simplify, sin, sqrt
from sympy_bela.sympy.calculus.util import function_range

x = Symbol("x", real=True)

CASES = [
    # function, domain, a point where the smallest value is taken, and one for the largest
    (1 / (x**2 + 1), S.Reals, None, 0),
    (exp(-(x**2)), S.Reals, None, 0),
    (x**4 - 2 * x**2 + 5, Interval.open(-sqrt(2), sqrt(2)), 1, 0),
    (x**3 - 3 * x, Interval.Ropen(-1, 2), 1, -1),
    (x**3 - 3 * x, Interval.open(-2, 2), 1, -1),
    (x**2, Interval.Lopen(-1, 1), 0, 1),
    (x**2, Interval.open(-1, 1), 0, None),
    (x * exp(-x), Interval(0, oo), 0, 1),
    (x**3, Interval.open(-1, 2), None, None),
]


@pytest.mark.parametrize("image", ["imageset", "function_range"])
@pytest.mark.parametrize("f,domain,lowest,highest", CASES, ids=str)
def test_an_end_is_in_the_image_when_it_is_a_value(image, f, domain, lowest, highest):
    found = imageset(Lambda(x, f), domain) if image == "imageset" else function_range(f, x, domain)
    assert isinstance(found, Interval)
    for point, end, is_open in ((lowest, found.start, found.left_open), (highest, found.end, found.right_open)):
        assert bool(is_open) == (point is None)
        if point is not None:
            assert domain.contains(point) == S.true
            assert simplify(f.subs(x, point) - end) == 0
    # No value is outside.
    for k in range(-40, 41):
        at = Rational(k, 8)
        if domain.contains(at) == S.true:
            assert found.contains(f.subs(x, at)) == S.true


def test_the_range_of_a_sine_on_an_open_interval():
    assert function_range(sin(x), x, Interval.open(0, pi)) == Interval.Lopen(0, 1)
