"""Power limits stay unevaluated while a symbolic base may be 1 or an exponent
slope may be 0; each specialization still evaluates correctly."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("at, growing, decaying", [(s.oo, s.oo, 0), (-s.oo, 0, s.oo)])
@pytest.mark.parametrize("direction", ["+", "+-"])
def test_symbolic_base_limit_defers_the_unit_base(at, growing, decaying, direction):
    x, a = s.symbols("x a")
    result = s.limit(a ** (3 * x + 2), x, at, dir=direction)
    assert result == s.Limit(a ** (3 * x + 2), x, at, dir=direction)
    assert result.subs(a, 1).doit() == 1
    assert result.subs(a, 2).doit() == growing
    assert result.subs(a, s.S.Half).doit() == decaying


def test_reciprocal_base_retains_unit_specialization():
    x, z = s.symbols("x z")
    k = s.Symbol("k", integer=True)
    e = (1 / (25 * z**2)) ** (2 * x + s.log(k) - k)
    result = s.limit(e, x, -s.oo, dir="+-")
    assert result == s.Limit(e, x, -s.oo, dir="+-")
    assert result.subs({z: s.Rational(1, 5), k: 1}).doit() == 1
    assert result.subs({z: 1, k: 1}).doit() == s.oo


@pytest.mark.parametrize("scale", [1, 3])
def test_limit_preserves_unit_base_for_singular_bessel_exponent(scale):
    x, y = s.symbols("x y")
    p = s.Symbol("p", positive=True)
    f = p ** (scale * s.bessely(y, x) / x)
    actual = s.limit(f, x, 0, dir="+")
    assert actual == s.Limit(f, x, 0, dir="+")
    assert actual.subs(p, 1).doit() == 1


@pytest.mark.parametrize("at", [-s.oo, s.oo])
@pytest.mark.parametrize("symbolic_base", [False, True])
def test_limit_defers_possibly_zero_imaginary_slope(at, symbolic_base):
    x, y, z = s.symbols("x y z")
    r = s.Symbol("r", real=True)
    base = -2 - r if symbolic_base else s.Integer(-2)
    f = base ** (s.I * y * z * x)
    actual = s.limit(f, x, at)
    assert actual == s.Limit(f, x, at)
    assert actual.subs(y, 0).doit() == 1
    assert actual.subs(z, 0).doit() == 1


@pytest.mark.parametrize("at", [-s.oo, s.oo])
@pytest.mark.parametrize("scale", [1, 3])
def test_nonreal_base_power_defers_possibly_zero_real_slope(at, scale):
    x = s.Symbol("x")
    r = s.Symbol("r", real=True)
    f = s.asin(s.pi) ** (scale * r * x)
    actual = s.limit(f, x, at)
    assert actual == s.Limit(f, x, at)
    assert actual.subs(r, 0).doit() == 1
