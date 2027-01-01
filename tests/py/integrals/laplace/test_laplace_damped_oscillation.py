"""A damped oscillation times a function: the frequency must reach every
part of the transform. Checked against the defining integral."""

import mpmath as mp
import pytest
import sympy_bela.sympy as s

t, z = s.symbols("t z")


@pytest.mark.parametrize(
    "f",
    [
        s.exp(-t) * s.cos(t) * s.erf(t),
        s.exp(-t) * s.sin(2 * t) * s.erf(t),
        s.exp(-t) * s.cosh(t / 2) * s.erf(t),
    ],
)
def test_damped_oscillation_times_erf(f):
    result = s.laplace_transform(f, t, z, noconds=True)
    assert not result.has(s.LaplaceTransform)
    g = s.lambdify(t, f, "mpmath")
    for point in (2, 6.3):
        expected = mp.quad(lambda x: mp.exp(-point * x) * g(x), [0, 1, 3, 12])
        assert abs(complex(result.subs(z, point).n()) - complex(expected)) < 1e-10


def test_damped_delayed_sine():
    f = (
        s.exp(-s.Rational(9, 2) * t)
        * s.sin(3 * t / 2 - 1)
        * s.Heaviside(3 * t / 2 - 1)
    )
    result = s.laplace_transform(f, t, z, noconds=True)
    # With t = u + 2/3: exp(-2*(z + 9/2)/3) times the transform of sin(3*u/2).
    for point in (1, 6.3):
        p = point + 4.5
        expected = mp.exp(-2 * p / 3) * 1.5 / (p**2 + 2.25)
        assert abs(complex(result.subs(z, point).n()) - complex(expected)) < 1e-14
