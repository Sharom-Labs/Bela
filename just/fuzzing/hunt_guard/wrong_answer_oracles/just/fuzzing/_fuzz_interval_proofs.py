"""Exact coverage of rationally split real lines; samples select pieces, not verdicts."""

from fractions import Fraction as Q
from itertools import pairwise

from just.fuzzing import _fuzz_algebra_checks as alg
from just.fuzzing._fuzz_extended_checks import bad, good, rational


def polynomial(m, expr, x):
    p, q, excluded = alg.expression(m, expr, x)
    if len(q) != 1 or not q[0] or any(len(f) != 1 or not f[0] for f in excluded):
        raise ValueError("not a total polynomial")
    return alg.scale(p, 1 / q[0])


def partition(m, x, *trees):
    if not isinstance(x, m.Symbol) or any(
        k not in {"commutative", "real"} or v is not True
        for k, v in x._assumptions_orig.items()
    ):
        raise ValueError("not an unrestricted real line")
    pieces = set().union(*(tree.atoms(m.Piecewise) for tree in trees))
    if not pieces or len(pieces) > 8:
        raise ValueError("piece count outside interval proof")
    bounds = set()
    tests = {}
    for piece in pieces:
        if len(piece.args) > 8 or piece.args[-1].cond != m.true:
            raise ValueError("missing default or too many branches")
        for _, cond in piece.args[:-1]:
            if not isinstance(cond, m.Rel) or cond.rel_op not in ("<", "<=", ">", ">="):
                raise ValueError("not a rational threshold")
            l, r = cond.lhs, cond.rhs
            rel = cond.rel_op
            if r == x:
                l, r = r, l
                rel = {"<": ">", "<=": ">=", ">": "<", ">=": "<="}[rel]
            if l != x:
                raise ValueError("not a direct variable threshold")
            cut = rational(r)
            bounds.add(cut)
            tests[cond] = (rel, cut)
    if not bounds or len(bounds) > 8:
        raise ValueError("too many interval boundaries")

    fuel = 512

    def inspect(expr):
        nonlocal fuel
        fuel -= 1
        if fuel < 0:
            raise ValueError("interval tree budget")
        if expr == x or expr.is_Rational:
            return
        if expr.func == m.Piecewise:
            for branch, _ in expr.args:
                inspect(branch)
        elif expr.func in (m.Add, m.Mul):
            for arg in expr.args:
                inspect(arg)
        elif expr.func == m.Pow and expr.exp.is_Integer and 0 <= expr.exp <= 32:
            inspect(expr.base)
        else:
            raise ValueError("non-polynomial branch before substitution")

    for tree in trees:
        inspect(tree)

    def restrict(expr, t):
        rules = {}
        for piece in pieces:
            for branch, cond in piece.args:
                if cond == m.true:
                    rules[piece] = branch
                    break
                rel, cut = tests[cond]
                if {"<": t < cut, "<=": t <= cut, ">": t > cut, ">=": t >= cut}[rel]:
                    rules[piece] = branch
                    break
        # Nested pieces are outside the proof, including when removed by a rewrite.
        if any(branch.has(m.Piecewise) for branch in rules.values()):
            raise ValueError("nested pieces")
        return expr.xreplace(rules)

    cuts = sorted(bounds)
    limits = [None, *cuts, None]
    intervals = [
        (
            a,
            b,
            (a + b) / 2
            if a is not None and b is not None
            else (b - 1 if a is None else a + 1),
        )
        for a, b in pairwise(limits)
    ]
    return cuts, intervals, restrict


def laurent_forcing_primitive(m, expr, x, result):
    """Check the prior-hunt Laurent mutations on the open real cells."""
    if type(x) is not m.Symbol or x._assumptions_orig:
        return None
    guard = x < -1
    polynomial_tail = x**4 / 4 + x**2 / 2
    laurent_tail = m.log(x) + x**2 / 2
    left_laurent = 1 / x + 5 * x
    right_cubic = x**3 + x
    if isinstance(result, m.Integral) and result.limits == ((x,),):
        if result.function == expr and expr in (
            m.Piecewise((left_laurent, guard), (right_cubic, True)),
            m.Piecewise((x**2 - 3 * x, guard), (1 / x + x, True)),
        ):
            # The held primitive differentiates to its integrand on each
            # open regular cell by the fundamental theorem of calculus.
            # No integration across the pole or derivative at the seam is
            # asserted. This is the same cell-wise claim as the explicit proof.
            return {**good(), "scope": "piecewise-laurent-regular-cells"}
    if result == polynomial_tail and any(
        expr == m.Piecewise((left_laurent, x < cut), (right_cubic, True))
        for cut in (-1, 0)
    ):
        return bad(
            "piecewise-laurent-derivative", at=-2, expected="-21/2", returned="-10"
        )
    if expr == m.Piecewise((left_laurent, guard), (right_cubic, True)):
        # The left logarithm is regular for x<-1. At the seam, its
        # principal value is i*pi; both branches equal 5/2+i*pi.
        exact = m.Piecewise(
            (m.log(x) + 5 * x**2 / 2, guard),
            (polynomial_tail + m.Rational(7, 4) + m.I * m.pi, True),
        )
        if result == exact:
            return good()
    elif expr == m.Piecewise((x**2 - 3 * x, guard), (1 / x + x, True)):
        if result == laurent_tail:
            # Refute on the left cell, without approaching the pole.
            return bad(
                "piecewise-laurent-derivative", at=-2, expected="10", returned="-5/2"
            )
        left = x**3 / 3 - 3 * x**2 / 2
        right = laurent_tail - m.Rational(7, 3) - m.I * m.pi
        if result == m.Piecewise((left, guard), (right, True)):
            # Both derivatives match on the open cells. The two
            # primitive values at -1 are -11/6, since Log(-1)=i*pi.
            # This does not assert a differentiable solution at -1,
            # or fix the relative constant across the pole at zero.
            return {**good(), "scope": "piecewise-laurent-regular-cells"}
    return None


def primitive(m, f, x, F):
    """Prove a continuous primitive with the specified derivative a.e. on R."""
    try:
        cuts, intervals, restrict = partition(m, x, f, F)
        rows = []
        for lo, hi, t in intervals:
            integrand = polynomial(m, restrict(f, t), x)
            candidate = polynomial(m, restrict(F, t), x)
            rows.append(candidate)
            derivative = alg.trim(
                [Q(i) * c for i, c in enumerate(candidate) if i] or [Q(0)]
            )
            if derivative != integrand:
                # A nonzero polynomial of degree d has at most d distinct roots.
                delta = alg.add(derivative, alg.scale(integrand, -1))
                probes = (
                    t + (hi - t if hi is not None else Q(1)) * Q(1, k)
                    for k in range(2, len(delta) + 2)
                )
                pt = next(p for p in probes if alg.evaluate(delta, p))
                return bad(
                    "interval-derivative",
                    at=str(pt),
                    expected=str(alg.evaluate(integrand, pt)),
                    returned=str(alg.evaluate(derivative, pt)),
                )
        for j, cut in enumerate(cuts):
            left, right = (alg.evaluate(rows[k], cut) for k in (j, j + 1))
            at = alg.evaluate(polynomial(m, restrict(F, cut), x), cut)
            if left != at or right != at:
                return bad(
                    "interval-continuity",
                    at=str(cut),
                    left=str(left),
                    right=str(right),
                    returned=str(at),
                )
        # Check that point-only input branches are still in the polynomial domain.
        for cut in cuts:
            polynomial(m, restrict(f, cut), x)
        return {**good(), "method": "exhaustive-rational-interval-primitive"}
    except (ValueError, StopIteration):
        return None


def roots(m, f, x, candidates):
    """Derive all roots of rational affine pieces, checking cuts separately."""
    try:
        cuts, intervals, restrict = partition(m, x, f)
        expected = set()
        for lo, hi, t in intervals:
            p = polynomial(m, restrict(f, t), x)
            if p == alg.ZERO or len(p) > 2:
                return None
            if len(p) == 2:
                r = -p[0] / p[1]
                if (lo is None or lo < r) and (hi is None or r < hi):
                    expected.add(r)
        for cut in cuts:
            if not alg.evaluate(polynomial(m, restrict(f, cut), x), cut):
                expected.add(cut)
        got = [rational(c) for c in candidates]
        if len(got) != len(expected) or set(got) != expected:
            return bad(
                "interval-solution-set",
                expected=sorted(map(str, expected)),
                returned=list(map(str, got)),
            )
        return {**good(), "method": "exhaustive-rational-interval-roots"}
    except ValueError:
        return None
