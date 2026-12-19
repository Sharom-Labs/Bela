"""PR #30454: principal-branch asech derivative, intentionally not 1.14's."""

import mpmath
import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("assumptions", [{}, {"real": True}, {"positive": True}])
def test_asech_derivative_master_form(assumptions):
    x = s.Symbol("x", **assumptions)
    # Exact master form, not an algebraically equivalent branch-sensitive root.
    expected = -s.sqrt(1 / (x + 1)) / (x * s.sqrt(1 - x))
    assert s.asech(x).diff(x) == expected
    assert s.asech(x).fdiff(1) == expected


def test_negative_real_branch_wrong_sign_in_114():
    x = s.Symbol("x")
    assert s.asech(x).diff(x).subs(x, -2) == s.sqrt(3) * s.I / 6


@pytest.mark.parametrize(
    "point",
    [(-2, 0), (-0.5, 0), (0.5, 0), (2, 0), (-2, 1), (-2, -1), (2, 1), (2, -1)],
)
def test_asech_derivative_against_numerical_differentiation(point):
    # Independent 80-digit differentiation of the function, not the formula.
    with mpmath.workdps(80):
        z = mpmath.mpc(*point)
        reference = mpmath.diff(mpmath.asech, z)
        x = s.Symbol("x")
        value = s.Rational(str(point[0])) + s.I * s.Rational(str(point[1]))
        result = s.asech(x).diff(x).subs(x, value).evalf(70)
        real, imag = result.as_real_imag()
        actual = mpmath.mpc(str(real), str(imag))
        assert abs(actual - reference) < mpmath.mpf("1e-65")
