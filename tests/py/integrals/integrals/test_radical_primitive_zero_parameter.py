import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("scale", [1, 2])
def test_inverse_cube_radical_primitive_at_zero_parameter(scale):
    x, y = s.symbols("x y")
    f = scale / (x * x + y * y) ** s.Rational(3, 2)
    primitive = s.integrate(f, x)
    for y0, x0 in [(0, 1), (0, -1), (1, 1), (-1, 1)]:
        slope = primitive.subs(y, y0).diff(x).subs(x, x0)
        assert slope == f.subs({y: y0, x: x0})


@pytest.mark.parametrize("reciprocal", [False, True])
def test_other_radical_primitives_keep_zero_parameter(reciprocal):
    x, a = s.symbols("x a")
    f = 1 / s.sqrt(a * a - x**-2) if reciprocal else s.sqrt(x * x - a * a) / x**4
    primitive = s.integrate(f, x)
    for a0 in (0, -1, 1):
        for x0 in (-2, 2):
            assert primitive.subs(a, a0).diff(x).subs(x, x0) == f.subs(a, a0).subs(
                x, x0
            )


@pytest.mark.parametrize("power", [None, 2, 3])
def test_reciprocal_quadratic_radical_has_no_unit_modulus_seam(power):
    x, a = s.symbols("x a")
    offset = s.Integer(3) if power is None else a**power
    f = 1 / (x * s.sqrt(x**2 + offset))
    primitive = s.integrate(f, x)
    if power is not None:
        for x0 in (1, -1):
            slope = primitive.subs(a, 0).diff(x).subs(x, x0)
            assert slope == f.subs(a, 0).subs(x, x0)
        primitive = primitive.subs(a, 1)
        f = f.subs(a, 1)
        offset = s.S.One
    assert not primitive.has(s.Piecewise)

    u = (3 + 4 * s.I) / 5
    seam = s.sqrt(offset * (u**2 - 1))
    error = (primitive.diff(x) - f).subs(x, seam).evalf(30)
    assert abs(complex(error)) < 1e-25
    for x0 in (1, -1):
        error = (primitive.diff(x) - f).subs(x, x0).evalf(30)
        assert abs(complex(error)) < 1e-25
