"""One-sided limits where a function has an infinite or a branch point."""

import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
p = s.Symbol("p", positive=True)
G, I, pi = s.EulerGamma, s.I, s.pi


@pytest.mark.parametrize("base", [2, s.Rational(1, 2), s.E, s.sqrt(2)])
@pytest.mark.parametrize("scale", [1, -3])
def test_power_with_a_pole_in_the_exponent(base, scale):
    grows = (base > 1) == (scale > 0)
    for side, up in (("+", grows), ("-", not grows)):
        f = base ** (scale / x)
        assert s.limit(f, x, 0, side) == (s.oo if up else 0)
        assert s.limit(f / (1 + f), x, 0, side) == (1 if up else 0)
        assert s.limit(3 + f, x, 0, side) == (s.oo if up else 3)


# The values are those at points next to zero, by the real integral of `Ei` and
# the principal logarithm.
@pytest.mark.parametrize(
    "f, side, value",
    [
        (s.Ei(-x) - s.log(x), "-", G - I * pi),
        (s.Ei(-x) - s.log(x), "+", G),
        (s.Ei(-p * x) - s.log(x), "+", G + s.log(p)),
        (s.Ei((-1 + I) * x) - s.log(x), "+", G + s.log(2) / 2 + 3 * I * pi / 4),
        (s.Ei(-x) - s.exp(-x) * s.log(x), "-", G - I * pi),
        (s.expint(1, -x) + s.log(x), "-", -G + I * pi),
        (s.Chi(-x) - s.log(x), "-", G - I * pi),
        (s.li(1 - x + I * x**2) - s.log(x), "+", G + I * pi),
    ],
)
def test_exponential_integral_and_logarithm(f, side, value):
    assert s.simplify(s.expand_log(s.limit(f, x, 0, side) - value)) == 0
