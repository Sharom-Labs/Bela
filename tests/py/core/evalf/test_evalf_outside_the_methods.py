"""Arguments that no numerical method covers leave the function as it is."""

import pytest
from sympy_bela.sympy import I, Rational, lerchphi, stieltjes


@pytest.mark.parametrize(
    "e",
    [
        stieltjes(2 + I, evaluate=False),
        stieltjes(Rational(7, 3) - 2 * I, Rational(1, 2), evaluate=False),
        lerchphi(-Rational(5, 2), 4, -(10**25) + I / 2, evaluate=False),
    ],
    ids=str,
)
def test_no_value(e):
    assert e.evalf().func == e.func


def test_real_order():
    # The integral of gamma_n: stieltjes(2) is known to these digits.
    assert abs(stieltjes(2).evalf() + 0.00969036319287232) < 1e-15
