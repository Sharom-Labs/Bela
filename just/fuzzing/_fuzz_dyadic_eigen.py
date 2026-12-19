"""Validate the zero multiplicity and exact roots of a dyadic 2x2 block."""

from collections import Counter
from fractions import Fraction as Q

from just.fuzzing._fuzz_extended_checks import bad, good, rational
from just.fuzzing._wigner_certificates import dyadic


def check(m, a, got):
    if (
        not isinstance(a, m.MatrixBase)
        or a.shape != (3, 3)
        or not isinstance(got, dict)
    ):
        return None
    if any(a[i, 2] != 0 for i in range(2)):
        return None
    if not isinstance(a[0, 0], m.Float):
        return opposite_sign_pair(m, a, got)
    t = a[0, 0]
    if abs(int(t._mpf_[2])) + int(t._mpf_[1]).bit_length() > 512:
        return None
    try:
        u = dyadic(t)
        v, w, x = (rational(a[i, j]) for i, j in ((0, 1), (1, 0), (1, 1)))
        det = u * x - v * w
        if not det:
            return None
        diag = rational(a[2, 2])
        expected_zeros = int(not diag)
        zero_count = sum(rational(k) for key, k in got.items() if key.is_zero is True)
        if zero_count > expected_zeros:
            return bad(
                "dyadic-block-zero-multiplicity",
                determinant=str(det),
                expected=expected_zeros,
                returned=str(zero_count),
            )
        trace = u + x
        d2 = trace**2 - 4 * det
        if d2 <= 0:
            return None
        # For real, distinct roots, match the two quadratic-formula values
        # and their multiplicities. Do not treat approximate roots as exact.
        mid = m.Rational(trace.numerator, trace.denominator) / 2
        d = m.sqrt(m.Rational(d2.numerator, d2.denominator)) / 2
        last = m.Rational(diag.numerator, diag.denominator)
        if got == dict(Counter((last, mid - d, mid + d))):
            return good()
    except (ValueError, TypeError, ArithmeticError, AttributeError):
        pass
    return None


def opposite_sign_pair(m, a, got):
    """Certify relative accuracy at the stored input's binary precision."""
    t = a[1, 0]
    if (
        a[0, 0] != 1
        or a[1, 1] != 1
        or a[2, 2] != 0
        or not a[0, 1].is_Integer
        or type(t) is not m.Float
        or not 2 <= t._prec <= 256
        or abs(int(t._mpf_[2])) > 512
        or len(got) != 3
        or got.get(m.S.Zero) != 1
        or any(k != 1 for k in got.values())
    ):
        return None
    radicand = int(a[0, 1]) * dyadic(t)
    if radicand <= 1:
        return None
    values = [v for v in got if v != 0]
    if any(
        type(v) is not m.Float
        or not t._prec <= v._prec <= 256
        or abs(int(v._mpf_[2])) > 512
        for v in values
    ):
        return None
    low, high = sorted(map(dyadic, values))
    if not low < 0 < high:
        return None
    # This is a block triangular matrix, so the nonzero exact roots are
    # 1±sqrt(radicand). Bound the relative forward error by 2**(-p),
    # without treating the returned wider floats as correctly rounded.
    eps = Q(2) ** -t._prec
    for actual, shift in ((-low, -1), (high, 1)):
        lo = actual / (1 + eps) - shift
        hi = actual / (1 - eps) - shift
        if hi < 0 or hi**2 < radicand or (lo > 0 and lo**2 > radicand):
            return None
    return {**good(), "scope": "input-precision-eigenvalue-enclosure"}
