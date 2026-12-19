"""Hypercomb must retain cancellation bits at enormous common magnitudes."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions

# Digits that SymPy gets wrong, and an imaginary part that is 0.
DIGIT_ADOPTIONS = load_adoptions("evalf_digits_adoptions.json")


@pytest.mark.parametrize("degree", ["2.0e+10", "20000000001.0", "-2.0e+10"])
@pytest.mark.parametrize("digits", [15, 30, 50])
def test_chebyshev_wide_hypercomb_precision(degree, digits):
    def run(M):
        argument = M.bessely(2**64 + 1, 1)
        expression = M.chebyshevt(M.Float(degree), argument)
        return M.srepr(expression.evalf(digits))

    # The imaginary residual is rounding error: an integer degree makes the
    # value real, and no digit of it is claimed.
    source = f"chebyshevt(Float('{degree}'), bessely(2**64 + 1, 1)).evalf({digits})"
    assert run(sympy_bela) == adopted_expected(DIGIT_ADOPTIONS, source, run(sympy))
