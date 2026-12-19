"""Audit a local real autonomous second-order IVP candidate without calling checkodesol."""

from fractions import Fraction

import sympy as s

from just.referee._referee import Uncertified, Value, evaluate


def _ball(expr, point, radius=0):
    coords = {
        key: Value(Fraction(value), rad=Fraction(radius))
        for key, value in point.items()
    }
    try:
        return evaluate(expr, coords, 128, analytic=True)
    except (Uncertified, ValueError, TypeError, ZeroDivisionError, NotImplementedError):
        return None


def _finite_real(ball):
    return ball is not None and ball.is_finite() and ball.imag.is_zero()


def audit(ode, f, candidate, anchor, value, slope):
    """Check a candidate, not the completeness of a list of branches.

    Inputs are exact SymPy expressions; the initial data are rational. A
    regular implicit chart needs a real analytic relation with nonzero F_y
    at the anchor. Do not cancel poles before inspecting the input equation.
    Anything outside the exact and interval checker's scope is inconclusive.
    """
    (x,) = f.args
    u = s.Dummy("value", real=True)
    source = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    potential = (source - f.diff(x, 2)).xreplace({f: u})
    if potential.has(x, f.func):
        return "inconclusive", "expected y double prime plus a function of y"
    initial_force = potential.subs({x: anchor, u: value})
    if initial_force.has(s.zoo, s.nan, s.oo, -s.oo):
        return "refuted", "original equation is singular at the prescribed value"
    if not isinstance(candidate, s.Equality):
        return "inconclusive", "not an equality"
    box = Fraction(1, 1024)
    if candidate.lhs == f and not candidate.rhs.has(f.func):
        y = candidate.rhs
        v, a = y.diff(x), y.diff(x, 2)
        point = {x: anchor}
        data = ((y, value), (v, slope))
        domain = [y]
    else:
        sides = [expr.xreplace({f: u}) for expr in (candidate.lhs, candidate.rhs)]
        relation = sides[0] - sides[1]
        if any(expr.has(f.func) for expr in sides):
            return "inconclusive", "unresolved dependent function"
        partial = relation.diff(u)
        point = {x: anchor, u: value}
        partial_ball = _ball(partial, point, box)
        if not _finite_real(partial_ball) or 0 in partial_ball:
            return "inconclusive", "no certified regular implicit chart"
        y = u
        v = -relation.diff(x) / partial
        a = v.diff(x) + v.diff(u) * v
        data = ((relation, 0), (v, slope))
        domain = sides
    domain.append(potential.xreplace({u: y}))
    if not all(_finite_real(_ball(expr, point, box)) for expr in domain):
        return "inconclusive", "no certified real domain at the anchor"
    for expr, target in data:
        difference = s.simplify(expr.subs(point) - target)
        if difference.is_zero is False:
            return "refuted", "initial value or slope mismatch"
        if difference != 0:
            return "inconclusive", "unresolved initial data"
    residual = source.xreplace({f: y, f.diff(x): v, f.diff(x, 2): a})
    if s.simplify(residual) == 0:
        return "verified", "exact residual and initial data on a regular local chart"
    samples = [point]
    if y != u:
        samples += [{x: anchor + offset * box / 2} for offset in (-1, 1)]
    for sample in samples:
        for radius in (0, box / 4):
            ball = _ball(residual, sample, radius)
            if ball is not None and ball.is_finite() and 0 not in ball:
                return "refuted", "residual enclosure excludes zero"
    return "inconclusive", "residual identity not proved"
