"""Independent exact test certificates; no symbolic engine or float arithmetic.

Racah's integer-factorial formula gives q*sqrt(r). Products in the 9j
recoupling sum share a square class. Square roots of rational squares and
rounding-midpoint comparisons use integer isqrt only. This is test-only
mathematics, never an implementation/fallback for the public API.
"""

from fractions import Fraction as Q
from math import factorial, isqrt, prod


def _factorial(x):
    x = Q(x)
    assert x.denominator == 1 and x >= 0
    return factorial(x.numerator)


def _delta_squared(a, b, c):
    sides = (a + b - c, a - b + c, -a + b + c)
    if any(x < 0 or x.denominator != 1 for x in sides):
        return Q(0)
    return Q(prod(_factorial(x) for x in sides), _factorial(a + b + c + 1))


def racah_certificate(args):
    """Return rational q,r such that the exact Racah coefficient is q*sqrt(r)."""
    a, b, c, d, e, f = map(Q, args)
    rad = (
        _delta_squared(a, b, e)
        * _delta_squared(c, d, e)
        * _delta_squared(a, c, f)
        * _delta_squared(b, d, f)
    )
    if not rad:
        return Q(0), Q(1)
    mins = (a + b + e, c + d + e, a + c + f, b + d + f)
    maxs = (a + b + c + d, a + d + e + f, b + c + e + f)
    total = Q(0)
    for z in range(int(max(mins)), int(min(maxs)) + 1):
        den = prod(_factorial(z - v) for v in mins) * prod(
            _factorial(v - z) for v in maxs
        )
        total += (-1) ** z * Q(_factorial(z + 1), den)
    phase = a + b + c + d
    assert phase.denominator == 1
    return (-1) ** int(phase) * total, rad


def _rational_sqrt(q):
    n, d = isqrt(q.numerator), isqrt(q.denominator)
    assert n * n == q.numerator and d * d == q.denominator
    return Q(n, d)


def nine_j_certificate(args):
    """Exact 9j q*sqrt(r), via a sum of three Racah factors per internal spin."""
    a, b, c, d, e, f, g, h, i = map(Q, args)
    top = 2 * min(a + i, b + f, d + h)
    assert top.denominator == 1
    common_rad = None
    total = Q(0)
    for kk in range(int(top) % 2, int(top) + 1, 2):
        k = Q(kk, 2)
        coeff, rad = Q(kk + 1), Q(1)
        for six in ((a, b, i, f, c, k), (d, f, h, b, e, k), (a, d, i, h, g, k)):
            q, r = racah_certificate(six)
            coeff *= q
            rad *= r
        if not coeff:
            continue
        if common_rad is None:
            common_rad = rad
        total += coeff * _rational_sqrt(rad / common_rad)
    return total, common_rad if common_rad is not None else Q(1)


def surd_ulp(q, rad, bits):
    """Spacing of binary floats at the exact nonzero surd."""
    squared = q * q * rad
    k = (squared.numerator.bit_length() - squared.denominator.bit_length()) // 2
    if Q(2) ** (2 * k) > squared:
        k -= 1
    return Q(2) ** (k - bits + 1)


def nearest_surd(q, rad, bits):
    """Correct binary rounding of q*sqrt(rad) by EXACT squared-midpoint tests."""
    if not q:
        return Q(0)
    squared = q * q * rad
    unit = surd_ulp(q, rad, bits)
    scaled_squared = squared / (unit * unit)
    floor = isqrt(scaled_squared.numerator // scaled_squared.denominator)
    midpoint_squared = Q((2 * floor + 1) ** 2, 4)
    if scaled_squared > midpoint_squared or (
        scaled_squared == midpoint_squared and floor % 2
    ):
        floor += 1
    return (1 if q > 0 else -1) * floor * unit


def dyadic(value):
    """Read the ACTUAL stored mpf tuple; no decimal formatter is involved."""
    sign, man, exp, _ = value._mpf_
    return (-1 if sign else 1) * Q(int(man)) * Q(2) ** int(exp)
