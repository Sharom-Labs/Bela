"""Master #29457/#29939: a possibly-zero factor invalidates strict claims."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.assumptions.satask import satask


@pytest.mark.parametrize("case", range(14))
def test_zero_sensitive_product_queries(case):
    x, y = S.symbols("x y")
    Q = S.Q
    rows = [
        (satask, Q.irrational(x * y), Q.irrational(x) & Q.rational(y), None),
        (
            satask,
            Q.irrational(x * y),
            Q.irrational(x) & Q.rational(y) & ~Q.zero(y),
            True,
        ),
        (satask, Q.irrational(x * y), Q.irrational(x) & Q.zero(y), False),
        (satask, Q.integer(x * y), Q.integer(x) & ~Q.rational(y), None),
        (satask, Q.integer(x * y), Q.integer(x) & ~Q.rational(y) & ~Q.zero(x), False),
        (satask, Q.integer(x * y), Q.zero(x) & Q.irrational(y), True),
        (satask, Q.imaginary(x * y), Q.imaginary(x) & Q.real(y), None),
        (satask, Q.imaginary(x * y), Q.imaginary(x) & Q.real(y) & ~Q.zero(y), True),
        (satask, Q.imaginary(x * y), Q.imaginary(x) & Q.zero(y), False),
        (satask, Q.real(x * y), Q.imaginary(x) & Q.real(y), None),
        (satask, Q.real(x * y), Q.imaginary(x) & Q.real(y) & ~Q.zero(y), False),
        (S.ask, Q.real(S.I * x), Q.real(x), None),
        (S.ask, Q.real(S.I * x), Q.real(x) & ~Q.zero(x), False),
        (S.ask, Q.real(S.I * x), Q.zero(x), True),
    ]
    query, proposition, assumptions, expected = rows[case]
    assert query(proposition, assumptions) is expected


def test_nonpositive_factor_can_make_imaginary_product_zero():
    y = S.Symbol("y")
    expression = 2 * S.I * (y + S.E) * (S.E * y + S.cos(S.E))
    assert S.ask(S.Q.real(expression), S.Q.nonpositive(y)) is None
    assert expression.subs(y, -S.E) == 0
    assert S.ask(S.Q.real(expression.subs(y, 0))) is False


def test_direct_real_query_with_imaginary_scale():
    x = S.Symbol("x")
    assert S.ask(S.Q.real(x / S.sqrt(-2)), S.Q.real(x)) is None
