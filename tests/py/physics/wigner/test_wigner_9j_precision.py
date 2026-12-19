"""#27974 / TSV1401: exact 9j recoupling, then one final numeric rounding.

The first two cases are the untouched original prec=64 doctest calls,
including Python half-integer floats in the second. Expected values come
from independent integer-factorial certificates, not a SymPy output string.
"""

from fractions import Fraction as Q

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.physics.wigner import wigner_9j

from just.fuzzing._wigner_certificates import (
    dyadic,
    nearest_surd,
    nine_j_certificate,
    surd_ulp,
)

CASES = [
    (1, 1, 1, 1, 1, 1, 1, 1, 0),
    (1 / 2, 1 / 2, 0, 1 / 2, 3 / 2, 1, 0, 1, 1),
    (0, 0, 0, 0, 0, 0, 0, 0, 0),
    (0, 0, 0, 0, 0.5, 0.5, 0, 0.5, 0.5),
    (3, 3, 2, 3, 3, 2, 3, 3, 2),
    (3, 5, 4, 3.5, 2.5, 4, 4.5, 4.5, 0),
    (1, 4, 3, 2.5, 4, 2.5, 2.5, 2, 3.5),
    (4, 4.5, 2.5, 2, 4, 4, 5, 3.5, 3.5),
    (1.0, 2.0, 3.0, 3, 2, 1, 2, 1, 3),
    (5, 5, 5, 5, 5, 5, 5, 5, 5),
    (2, 2, 2, 2, 2, 2, 2, 2, 2),
    (4, 4, 4, 4, 4, 4, 4, 4, 4),
    (1, 1, 3, 1, 1, 1, 1, 1, 1),
]


def test_original_exact_certificates():
    for args, target in zip(CASES[:2], (Q(1, 18), Q(1, 6)), strict=True):
        q, rad = nine_j_certificate(args)
        assert q * q * rad == target * target
        assert q > 0
        assert wigner_9j(*args) == s.Rational(target.numerator, target.denominator)


@pytest.mark.parametrize("args", CASES)
@pytest.mark.parametrize("digits", [1, 2, 4, 15, 32, 64, 100])
def test_independent_exact_binary_precision(args, digits):
    q, rad = nine_j_certificate(args)
    actual = wigner_9j(*args, prec=digits)
    if not q:
        assert actual is s.S.Zero
    else:
        assert isinstance(actual, s.Float)
        if digits == 64:
            assert actual._prec == 216
        stored = dyadic(actual)
        if args in CASES[:2]:
            assert stored == nearest_surd(q, rad, actual._prec)
        else:
            # Ordinary evalf is not universally correctly rounded (pin agrees).
            # Certify one binary ulp using EXACT squared rational bounds instead
            # of weakening decimal checks or changing the global evalf engine.
            assert (stored > 0) == (q > 0)
            ulp = surd_ulp(q, rad, actual._prec)
            lower, upper = max(Q(0), abs(stored) - ulp), abs(stored) + ulp
            assert lower**2 <= q * q * rad <= upper**2


@pytest.mark.parametrize("args", CASES)
def test_exact_path_and_prec_zero(args):
    q, rad = nine_j_certificate(args)
    actual = wigner_9j(*args)
    assert wigner_9j(*args, prec=0) == actual
    squared = q * q * rad
    assert (
        s.simplify(actual**2 - s.Rational(squared.numerator, squared.denominator)) == 0
    )
    assert s.sign(actual) == (1 if q > 0 else -1 if q < 0 else 0)


def test_invalid_non_half_integer_still_raises_without_adopting_new_wording():
    with pytest.raises(ValueError):
        wigner_9j(0.51, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5)
