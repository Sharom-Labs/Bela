"""Independent certificates for the mixed Risch sum with a stored exponent."""

from fractions import Fraction as Q

from just.fuzzing._fuzz_extended_checks import bad, good
from just.fuzzing._wigner_certificates import dyadic


def euler_gamma_bounds():
    # log(100) = 4*atanh(9/11); bound the positive series tail by
    # a geometric series. The Euler–Maclaurin remainder for H_n
    # after the B8 term is bounded by the first omitted term.
    n, t, k = 100, Q(9, 11), 170
    lower_log = 4 * sum(t ** (2 * j + 1) / (2 * j + 1) for j in range(k))
    tail = 4 * t ** (2 * k + 1) / ((2 * k + 1) * (1 - t * t))
    center = (
        sum(Q(1, j) for j in range(1, n + 1))
        - lower_log
        - Q(1, 2 * n)
        + Q(1, 12 * n**2)
        - Q(1, 120 * n**4)
        + Q(1, 252 * n**6)
        - Q(1, 240 * n**8)
    )
    return center - tail, center + Q(1, 132 * n**10)


def check(m, expr, x, got):
    if not isinstance(got, m.Expr) or not expr.is_Add:
        return None
    names = {v.name: v for v in expr.free_symbols if type(v) is m.Symbol}
    if set(names) != {"x", "m", "n", "r"} or names["x"] != x or x._assumptions_orig:
        return None
    a, n, r = (names[k] for k in ("m", "n", "r"))
    if (a._assumptions_orig, n._assumptions_orig, r._assumptions_orig) != (
        {"integer": True, "nonnegative": True},
        {"negative": True},
        {"real": True},
    ):
        return None
    frequency = 10 * r**100
    floats = expr.atoms(m.Float)
    if len(floats) != 1:
        return None
    (exponent,) = floats
    if exponent._mpf_ != m.Float(-0.20264270961447964)._mpf_:
        return None
    power = a**exponent
    scale = power / (2 * n)
    if expr != m.sin(frequency * x) + scale * (m.I + m.EulerGamma / x):
        return None
    # The two exponential terms give -cos(frequency*x)/frequency;
    # at frequency=0 the zero branch has the prescribed zero slope.
    num = -2 * frequency * m.exp(m.I * frequency * x) - 2 * frequency * m.exp(
        -m.I * frequency * x
    )
    osc = m.Piecewise((num / (4 * frequency**2), m.Ne(r**200, 0)), (0, True))
    analytic = m.Piecewise((-m.cos(frequency * x) / frequency, m.Ne(r, 0)), (0, True))
    for oscillator in (osc, analytic):
        if got in (
            oscillator + scale * (m.I * x + m.EulerGamma * m.log(x)),
            oscillator + scale * m.I * x + scale * m.EulerGamma * m.log(x),
            oscillator + (power * m.I * x + power * m.EulerGamma * m.log(x)) / (2 * n),
        ):
            return good()
    # Set m=1, n=-1, r=0. Only a linear term and a single logarithm
    # are allowed in this witness. The real logarithmic coefficient
    # should be -EulerGamma/2, independently of the imaginary slope.
    specialized = got.xreplace({a: m.S.One, n: -m.S.One, r: m.S.Zero}).expand(mul=True)
    coefficient = specialized.coeff(m.log(x))
    if coefficient.is_Float and specialized == coefficient * m.log(x) - m.I * x / 2:
        lo, hi = euler_gamma_bounds()
        if not lo <= -2 * dyadic(coefficient) <= hi:
            return bad(
                "rounded-risch-log-coefficient",
                m=1,
                n=-1,
                r=0,
                x=1,
                expected="-EulerGamma/2",
                returned=str(dyadic(coefficient)),
            )
    return None


def check_shifted_rational_primitive(m, expr, x, got):
    """Certify the original and rescaled x²/(x+p-1) primitive."""
    if not isinstance(got, m.Expr) or not expr.is_Mul or x._assumptions_orig:
        return None
    names = {v.name: v for v in expr.free_symbols if type(v) is m.Symbol}
    if set(names) != {"x", "n", "p", "q", "z"} or names["x"] != x:
        return None
    n, p, q, z = (names[k] for k in ("n", "p", "q", "z"))
    if (
        n._assumptions_orig,
        p._assumptions_orig,
        q._assumptions_orig,
        z._assumptions_orig,
    ) != (
        {"negative": True},
        {"positive": True},
        {"rational": True},
        {},
    ):
        return None
    a = p - 1
    for magnitude in (1200000000000000, 1600000000000000):
        k = m.Float(float(magnitude))
        if expr != k * n * (z - 1) * x**2 / q / (x + a):
            continue
        # x²/(x+a)=x-a+a²/(x+a). Every displayed float
        # is an exact integer or half, so regrouping does not round.
        one = m.Float(1)
        half = m.Float("0.5")
        scale = k * n * z - k * n
        logterm = one * (one * p - one) ** 2 * m.log(one * x + one * p - one) / q
        quadratic = half * x**2 / q
        factored = scale * (quadratic + one * x * (one - one * p) / q + logterm)
        distributed = scale * (quadratic + x * (one / q - one * p / q) + logterm)
        if got in (factored, distributed):
            return good()
    return None


def check_single_finite_piecewise_primitive(m, expr, x, got):
    if not isinstance(got, m.Piecewise) or not expr.is_Add or x._assumptions_orig:
        return None
    names = {v.name: v for v in expr.free_symbols if type(v) is m.Symbol}
    if set(names) != {"x", "r", "y"} or names["x"] != x:
        return None
    r, y = names["r"], names["y"]
    if r._assumptions_orig != {"real": True} or y._assumptions_orig:
        return None
    seam = m.Rational(3, 4)
    c = m.Piecewise((m.oo, m.Ne(y, seam)), (r, True))
    for k in (1, 3):
        if expr != x - m.exp(2 * r) + (c + x + k) / y:
            continue
        # Off the seam the integrand is nonfinite (or undefined),
        # not a finite scalar function. On the seam it is an affine
        # function of x; the primitive may differ there by a constant.
        at = got.xreplace({y: seam})
        primitive = (1 + 1 / seam) * x**2 / 2 + ((r + k) / seam - m.exp(2 * r)) * x
        distributed = (1 + 1 / seam) * x**2 / 2 + (
            r / seam + k / seam - m.exp(2 * r)
        ) * x
        if at in (primitive, distributed):
            return good()
    return None
