"""The values adopted instead of SymPy's in `data/evalf_digits_adoptions.json`:
every digit shown is right, and no digit is shown of a part that is zero.

`truth` is the value with over 60 more digits than asked for, from SymPy
evaluated with three times the digits plus 100; a part below `10**-60` of the
other is zero there.
"""

import mpmath
import pytest
from core_adoption_expectations import load_adoptions
from sympy_bela import sympy as sp

ADOPTIONS = load_adoptions("evalf_digits_adoptions.json")


@pytest.mark.parametrize("source", ADOPTIONS)
def test_adopted_digits_are_right(source):
    names = dict(vars(sp), n=sp.Symbol("n"), x=sp.Symbol("x"))
    parts = eval(source, names).as_real_imag()
    with mpmath.workprec(1000):
        for part, truth in zip(parts, ADOPTIONS[source]["truth"]):
            truth = mpmath.mpf(truth)
            if not part.is_Float:
                assert truth == 0
            elif part._prec == 1:
                continue  # no digit claimed
            else:
                # within one unit of the last bit
                error = abs(mpmath.mpf(part._mpf_) - truth)
                assert error <= abs(truth) * mpmath.mpf(2) ** (1 - part._prec)
