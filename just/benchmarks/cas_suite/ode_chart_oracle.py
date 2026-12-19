"""Independent second-order chart substitution and Arb refutation probes."""

from fractions import Fraction

import sympy as s

from just.referee._referee import Uncertified, Value, evaluate


def chart(ode, f, solution):
    x = f.args[0]
    u = s.Dummy("value")
    if solution.lhs == f and not solution.rhs.has(f):
        y = solution.rhs
        v, a = y.diff(x), y.diff(x, 2)
        substitutions = {f: y, f.diff(x): v, f.diff(x, 2): a}
        return x, u, None, v, ode.xreplace(substitutions)
    relation = (solution.lhs - solution.rhs).xreplace({f: u})
    partial = relation.diff(u)
    if partial == 0 or relation.has(f.func):
        raise ValueError("not a regular implicit chart")
    v = s.cancel(-relation.diff(x) / partial)
    a = v.diff(x) + v.diff(u) * v
    return x, u, relation, v, ode.xreplace({f: u, f.diff(x): v, f.diff(x, 2): a})


def probe(expr, points):
    """Zero-containing balls corroborate but do not certify an identity."""
    reports = []
    for point in points:
        for radius in (Fraction(0), Fraction(1, 1024)):
            coords = {
                symbol: Value(Fraction(value), rad=radius)
                for symbol, value in point.items()
            }
            try:
                ball = evaluate(expr, coords, 128, analytic=True)
            except (Uncertified, ValueError, ZeroDivisionError, NotImplementedError):
                reports.append("unsupported")
            else:
                reports.append("contains-zero" if 0 in ball else "excludes-zero")
    return reports
