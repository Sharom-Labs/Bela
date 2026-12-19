"""Master #30180: shared real hypertangent denominator bounds."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.integrals.prde import prde_special_denom
from sympy_bela.sympy.integrals.rde import special_denom
from sympy_bela.sympy.integrals.risch import DifferentialExtension


def tower():
    x, t = S.symbols("x t")
    return t, DifferentialExtension(
        extension={"D": [S.Poly(1, x), S.Poly(t**2 + 1, t)]}
    )


def test_hypertangent_nontrivial_denominator():
    t, de = tower()
    a, b, one = S.Poly(t, t), S.Poly(t, t), S.Poly(1, t)
    rhs, den = S.Poly(-2 * t**2 + t, t), S.Poly(t**2 + 1, t)
    assert special_denom(a, b, one, rhs, den, de) == (a, rhs, rhs, den)
    assert prde_special_denom(a, b, one, [(rhs, den)], de) == (
        a,
        rhs,
        [(rhs, one)],
        den,
    )
    q = 1 / den.as_expr()
    assert (
        S.cancel(t * (t**2 + 1) * S.diff(q, t) + t * q - rhs.as_expr() / den.as_expr())
        == 0
    )
    assert de.t == t


@pytest.mark.parametrize("coefficient", [1, 2, 4])
def test_cancellation_sharpening_requires_even_index(coefficient):
    t, de = tower()
    one, zero = S.Poly(1, t), S.Poly(0, t)
    b = S.Poly(coefficient * t, t)
    if coefficient % 2:
        expected_b, expected_h = b, one
    else:
        expected_b, expected_h = zero, S.Poly((t**2 + 1) ** (coefficient // 2), t)
    assert special_denom(one, b, one, zero, one, de) == (
        one,
        expected_b,
        zero,
        expected_h,
    )
    assert prde_special_denom(one, b, one, [(zero, one)], de) == (
        one,
        expected_b,
        [(zero, one)],
        expected_h,
    )
    if coefficient % 2 == 0:
        q = 1 / expected_h.as_expr()
        assert S.cancel((t**2 + 1) * S.diff(q, t) + coefficient * t * q) == 0
    assert de.t == t
