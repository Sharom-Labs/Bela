"""Taylor loops use an exact term count or decline an unproved count."""

import pytest
import sympy_bela.sympy as s

# Taylor polynomials at the positive-axis germ, truncated below x**3.
# Each row is (coefficient of z**0, z**1, z**3, z**5), except cos.
R = s.Rational
pi_root = s.sqrt(s.pi)


@pytest.fixture(params=["series", "nseries"])
def expand(request):
    if request.param == "series":
        return lambda f, x: s.series(f, x, 0, 3)
    return lambda f, x: f.nseries(x, 0, 3)


FUNCTIONS = {
    "sin": (0, 1, -R(1, 6), R(1, 120)),
    "cos": (1, 0, 0, 0),
    "tan": (0, 1, R(1, 3), R(2, 15)),
    "acos": (s.pi / 2, -1, -R(1, 6), -R(3, 40)),
    "erf": (0, 2 / pi_root, -2 / (3 * pi_root), 1 / (5 * pi_root)),
    "erfi": (0, 2 / pi_root, 2 / (3 * pi_root), 1 / (5 * pi_root)),
    "sinh": (0, 1, R(1, 6), R(1, 120)),
}


@pytest.mark.parametrize("function", FUNCTIONS)
@pytest.mark.parametrize("exponent", [R(1, 2), s.Integer(2), s.Float("1.5")])
def test_function_numeric_ceiling(exponent, function, expand):
    x = s.Symbol("x")
    z = x**exponent
    terms = zip((0, 1, 3, 5), FUNCTIONS[function], strict=True)
    expected = sum(coefficient * z**i for i, coefficient in terms if i * exponent < 3)
    if function == "cos" and exponent == R(1, 2):
        expected = 1 - x / 2 + x**2 / 24
    assert expand(getattr(s, function)(z), x) == expected + s.O(x**3)


@pytest.mark.parametrize("function", FUNCTIONS)
@pytest.mark.parametrize(
    "exponent", [s.pi, s.E, s.GoldenRatio, s.Symbol("p", positive=True)]
)
def test_declines_uncertified_taylor_term_count(exponent, function, expand):
    x = s.Symbol("x")
    with pytest.raises(NotImplementedError, match="cannot certify"):
        expand(getattr(s, function)(x**exponent), x)
