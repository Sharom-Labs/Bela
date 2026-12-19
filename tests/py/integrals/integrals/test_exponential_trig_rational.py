"""Exponential/trigonometric integrals with a rational factor (T0759)."""

import mpmath as mp
import pytest
from hypothesis import given, strategies as st

import sympy_bela.sympy as s

x = s.Symbol("x")


def check_primitive(f):
    F = s.integrate(f, x)
    assert not F.has(s.Integral)
    assert F.free_symbols <= {x}
    derivative = F.diff(x)
    for at in (s.Rational(-2, 5), s.Rational(7, 5), (2 + s.I) / 3):
        point = at.evalf(45)
        lhs = derivative.subs(x, point).evalf(35)
        rhs = f.subs(x, point).evalf(35)
        assert abs(complex(lhs - rhs)) < 1e-20
    return F


def test_issue_3880_integrates_exponential_sine_cosine_and_rational_factor():
    f = s.exp(x) * s.cos(2 * x) * s.sin(2 * x) * (x**3 + x**2) / (2 * (x**2 + x + 1))
    F = check_primitive(f)
    # Integrate across a cut of an individual Ei term: the branch
    # correction must make the real-axis primitive continuous there.
    delta = F.subs(x, 2).evalf(30) - F.subs(x, -1).evalf(30)
    with mp.workdps(30):
        expected = mp.quad(
            lambda t: (
                mp.exp(t)
                * mp.cos(2 * t)
                * mp.sin(2 * t)
                * (t**3 + t**2)
                / (2 * (t**2 + t + 1))
            ),
            [-1, 0, 1, 2],
        )
    assert abs(complex(delta) - complex(expected)) < 1e-14


@pytest.mark.slow
@given(
    a=st.integers(1, 4),
    b=st.integers(1, 4),
    h=st.integers(-2, 2),
    k=st.integers(1, 5),
    sine=st.booleans(),
)
def test_exponential_trig_rational_primitive_differentiates_back(a, b, h, k, sine):
    wave = (s.sin if sine else s.cos)(b * x)
    check_primitive(s.exp(a * x) * wave * (x**2 + 2 * x + 3) / ((x - h) ** 2 + k))
