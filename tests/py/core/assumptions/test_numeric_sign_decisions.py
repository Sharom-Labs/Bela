"""The sign of a number without symbols is decided numerically, and every
decision is true.

`is_positive` and `is_negative` of a sum of numbers (nested radicals,
inverse trigonometric functions, logarithms) are read off a numerical
evaluation. A decided answer must match the sign of the exact value, also
when the value is a near cancellation such as `sqrt(2) - r + 10**-k` with
`r` a 60-digit rational approximation of `sqrt(2)`; a value well away from
zero must be decided.

References: mpmath with 120 digits, computed alongside the expression.
"""

import mpmath
from sympy_bela.sympy import E, Rational, acos, atan, exp, log, pi, sqrt
from hypothesis import example, given
from hypothesis import strategies as st

DPS = 120


def leaf():
    rational = st.tuples(st.integers(-9, 9).filter(bool), st.integers(1, 9)).map(
        lambda pq: (Rational(*pq), lambda: mpmath.mpf(pq[0]) / pq[1])
    )
    root = st.integers(2, 30).map(lambda n: (sqrt(n), lambda: mpmath.sqrt(n)))
    constant = st.sampled_from([(pi, lambda: +mpmath.pi), (E, lambda: +mpmath.e)])
    return st.one_of(rational, root, constant)


def unary(child):
    """Real functions of a real argument, defined everywhere."""
    forms = [
        (lambda a: sqrt(1 + a**2), lambda v: mpmath.sqrt(1 + v**2)),
        (lambda a: atan(a), mpmath.atan),
        (lambda a: acos(1 / (1 + a**2)), lambda v: mpmath.acos(1 / (1 + v**2))),
        (lambda a: log(1 + a**2), lambda v: mpmath.log(1 + v**2)),
        (lambda a: exp(atan(a)), lambda v: mpmath.exp(mpmath.atan(v))),
    ]
    return st.tuples(st.sampled_from(forms), child).map(
        lambda fc: (fc[0][0](fc[1][0]), lambda: fc[0][1](fc[1][1]()))
    )


def binary(child):
    forms = [
        (lambda a, b: a + b, lambda u, v: u + v),
        (lambda a, b: a - b, lambda u, v: u - v),
        (lambda a, b: a * b, lambda u, v: u * v),
    ]
    return st.tuples(st.sampled_from(forms), child, child).map(
        lambda f: (f[0][0](f[1][0], f[2][0]), lambda: f[0][1](f[1][1](), f[2][1]()))
    )


numbers = st.recursive(leaf(), lambda child: unary(child) | binary(child), max_leaves=6)


def value(build):
    with mpmath.workdps(DPS):
        return build()


def check(e, v, decisive):
    """A decided sign is the sign of the exact value `v`."""
    pos, neg = e.is_positive, e.is_negative
    assert pos is None or pos == (v > 0), (e, v, pos)
    assert neg is None or neg == (v < 0), (e, v, neg)
    if decisive:
        assert pos is not None and neg is not None, (e, v)


@given(numbers)
def test_signs_of_real_numbers_are_true(number):
    e, build = number
    v = value(build)
    check(e, v, decisive=abs(v) > mpmath.mpf(10) ** -6)
    # The digits shown are right too (the same measured evaluation).
    if not e.is_Rational:
        with mpmath.workdps(DPS):
            shown = mpmath.mpf(str(e.evalf(30)))
            assert abs(shown - v) <= mpmath.mpf(10) ** -27 * max(1, abs(v)), (
                e,
                shown,
                v,
            )


@example((sqrt(2), lambda: mpmath.sqrt(2)), 30, 1)
@example((sqrt(2), lambda: mpmath.sqrt(2)), 50, -1)
@example(
    (
        atan(Rational(1, 3)) + sqrt(5),
        lambda: mpmath.atan(mpmath.mpf(1) / 3) + mpmath.sqrt(5),
    ),
    40,
    0,
)
@given(numbers, st.integers(10, 50), st.sampled_from([-1, 0, 1]))
def test_near_cancellations_are_never_misjudged(number, k, s):
    """`t - r + s*10**-k` with `r` within 10**-60 of `t`."""
    t, build = number
    v = value(build)
    with mpmath.workdps(DPS):
        r = Rational(int(mpmath.nint(v * mpmath.mpf(10) ** 60)), 10**60)
        shift = Rational(s, 10**k)
        exact = v - mpmath.mpf(r.p) / r.q + mpmath.mpf(s) / mpmath.mpf(10) ** k
    e = t - r + shift
    if exact == 0 or e.is_Rational:
        return
    check(e, exact, decisive=False)
