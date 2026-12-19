"""Exact residual for rotated half-angle forms of biquadratic roots."""

from fractions import Fraction as Q
from math import isqrt

from just.fuzzing._fuzz_extended_checks import rational


def _square_root(q):
    n, d = isqrt(q.numerator), isqrt(q.denominator)
    return Q(n, d) if n * n == q.numerator and d * d == q.denominator else None


def _append(out, rad, phase, factor):
    """Add factor * i**phase * sqrt(rad), merging rational-square ratios."""
    if not rad or not factor:
        return
    if phase % 4 >= 2:
        factor = -factor
    phase %= 2
    for key in out:
        base, j = key
        if phase == j and (scale := _square_root(rad / base)) is not None:
            out[key] += factor * scale
            return
    out[rad, phase] = factor


def _monomial(m, factors, denominator):
    """Return the positive magnitude to an integer power and the i phase."""
    power, phase = Q(1), 0
    for t in factors:
        if t == m.I:
            phase += 1
        elif t.func == m.Pow:
            base, exp = rational(t.base), rational(t.exp) * denominator
            if base <= 0 or exp.denominator != 1 or abs(exp) > 16:
                raise ValueError("not a positive rational power at this order")
            power *= base ** int(exp)
        else:
            c = rational(t)
            if c < 0:
                phase += 2
            power *= abs(c) ** denominator
    return power, phase % 4


def half_angle_form(m, expr, coefficients):
    """Return an exact description only if the expression is a root of the quartic.

    Terms have a common positive scale, a Gaussian unit, and sin or cos of
    the same arctangent half angle. Squaring first retains the correlations
    between sin and cos that a separate resultant for each term loses.
    """
    if len(coefficients) != 5 or coefficients[1] or coefficients[3]:
        return None
    terms = m.Add.make_args(expr)
    if not 2 <= len(terms) <= 4:
        return None
    scale = argument = None
    components = []
    try:
        for term in terms:
            factors = m.Mul.make_args(term)
            trig = [t for t in factors if t.func in (m.sin, m.cos)]
            if len(trig) != 1:
                return None
            (trig,) = trig
            angle_scale, angle = trig.args[0].as_coeff_Mul()
            if angle_scale != m.S.Half or angle.func != m.atan:
                return None
            if argument is None:
                argument = angle.args[0]
            elif angle.args[0] != argument:
                return None
            weight, phase = _monomial(m, (t for t in factors if t != trig), 4)
            if not weight or scale is not None and weight != scale:
                return None
            scale = weight
            components.append((trig.func == m.cos, phase))
        d, phase = _monomial(m, m.Mul.make_args(argument), 2)
        if phase % 2:
            return None
    except (ValueError, AttributeError):
        return None
    sign = -1 if phase == 2 else 1

    # cos(h)^2, sin(h)^2 = (1 ± 1/sqrt(1+d))/2;
    # sin(h)*cos(h) = sign*sqrt(d)/(2*sqrt(1+d)).
    # The common scale squared is sqrt(scale).
    square = {}
    for ci, i in components:
        for cj, j in components:
            if ci == cj:
                _append(square, scale, i + j, Q(1, 2))
                _append(square, scale / (1 + d), i + j, Q(1 if ci else -1, 2))
            else:
                _append(square, scale * d / (1 + d), i + j, Q(sign, 2))

    c, _, b, _, a = coefficients
    residual = {(Q(1), 0): c}
    for (u, i), left in square.items():
        _append(residual, u, i, b * left)
        for (v, j), right in square.items():
            _append(residual, u * v, i + j, a * left * right)
    if any(residual.values()):
        return None
    return scale, d, sign, components
