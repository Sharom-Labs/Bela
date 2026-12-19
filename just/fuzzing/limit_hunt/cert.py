"""Independent local certificates; never call limit, series or nseries."""

import sympy as s
from flint import arb, fmpq

T = s.Symbol("hunt_t", positive=True)


class Unsupported(ValueError):
    pass


def analytic(e):
    """Sufficient grammar for analytic germs through zero."""
    if not e.has(T):
        return e.is_finite is True and not e.has(s.Float)
    if e == T:
        return True
    if e.is_Add or e.is_Mul:
        return all(map(analytic, e.args))
    if e.is_Pow and analytic(e.base):
        if e.exp.is_Integer and e.exp >= 0:
            return True
        b = e.base.xreplace({T: s.S.Zero})
        return (e.exp.is_Integer and b.is_zero is False) or (
            b.is_positive is True and analytic(e.exp)
        )
    if e.func in (s.exp, s.sin, s.cos, s.sinh, s.cosh, s.atan) and analytic(e.args[0]):
        return e.func != s.atan or e.args[0].xreplace({T: s.S.Zero}).is_real is True
    return (
        e.func == s.log
        and analytic(e.args[0])
        and e.args[0].xreplace({T: s.S.Zero}).is_positive is True
    )


def leading(e, stop=16):
    """First nonzero derivative of analytic numerator/denominator at 0."""
    n, d = s.together(e).as_numer_denom()
    if not analytic(n) or not analytic(d):
        raise Unsupported("not certified meromorphic")

    def first(a):
        for k in range(stop):
            c = s.expand(a.xreplace({T: s.S.Zero}))
            if c.is_zero is False and c.is_finite is True:
                return k, c / s.factorial(k)
            if c.is_zero is not True:
                raise Unsupported(f"undecided coefficient {c}")
            a = s.diff(a, T)
        return None

    den = first(d)
    if den is None:
        raise Unsupported("denominator order exceeds budget")
    num = first(n)
    return (num[0] - den[0], num[1] / den[1]) if num else (stop - den[0], None)


def limit_value(e):
    k, c = leading(e, stop=10)
    if k > 0:
        return s.S.Zero
    if c is None:
        raise Unsupported("coefficient budget")
    if k == 0:
        return c
    if c.is_positive or c.is_negative:
        return s.oo if c.is_positive else -s.oo
    raise Unsupported("unsigned pole")


def residual(f, p, n):
    # Identity bypass is only for already normalized, identical germ trees.
    if f == p:
        return True
    k, c = leading(f - p, stop=20)
    if c is None and k < n:
        raise Unsupported("jet budget less than requested order")
    return k >= n


def ball(e, t):
    if e == T:
        return t
    if e.is_Rational:
        return arb(fmpq(int(e.p), int(e.q)))
    if e == s.pi:
        return arb.pi()
    if e.is_Add:
        return sum((ball(a, t) for a in e.args), arb(0))
    if e.is_Mul:
        return __import__("functools").reduce(
            lambda a, b: a * b, (ball(a, t) for a in e.args), arb(1)
        )
    if e.is_Pow and e.exp.is_Integer:
        return ball(e.base, t) ** int(e.exp)
    if e.func in (s.exp, s.sin, s.cos, s.log):
        return getattr(ball(e.args[0], t), e.func.__name__)()
    raise Unsupported("no Arb rule")


def full_tail(e, candidate):
    """Certify shrinking *entire* tails, not convergence from samples.

    The formal analytic check supplies continuity at 0. The outer ball
    containing 0 prevents accidental pole certification; the four Arb
    enclosures supply independent quantitative evidence."""
    if not analytic(e):
        return False
    try:
        for k in (6, 10, 14, 18):
            r = arb(fmpq(1, 2**k))
            out = ball(e, arb(0, r)) - ball(candidate, arb(0))
            if not out.is_finite() or not abs(out) < arb(fmpq(1, 2 ** (k // 2))):
                return False
        return True
    except Unsupported:
        return False


def sequence_limits(e, x, z):
    """Prove attained distinct limits by exact phase reduction for k>=1."""
    k = s.Symbol("hunt_k", integer=True, positive=True)
    phases = (s.pi / 2 + 2 * s.pi * k, 3 * s.pi / 2 + 2 * s.pi * k)
    if e == s.sin(1 / x) and z == 0:
        paths = [1 / p for p in phases]  # monotone to zero from the right
    elif e == s.sin(x) and z in (s.oo, -s.oo):
        paths = [p if z == s.oo else -p for p in phases]
    else:
        raise Unsupported("no exact witness family")
    values = tuple(s.expand_trig(e.xreplace({x: p})) for p in paths)
    if set(values) != {s.S.One, s.S.NegativeOne}:
        raise Unsupported(f"phase reduction did not certify {values}")
    return tuple(sorted(values))
