"""Exact real-line certificates, independent of the production solver and sets.

All relation arithmetic retains the product of the original denominators.
The comparison partitions at the union of input and output boundaries.
"""

import itertools
from functools import cache
from math import prod
from operator import eq, ge, gt, le, lt, ne

import sympy as S
from flint import arb, ctx, fmpq

X = S.Symbol("x")
ZERO, ONE = (S.Poly(k, X, domain=S.QQ) for k in (0, 1))
REL = {"==": eq, "!=": ne, ">=": ge, ">": gt, "<=": le, "<": lt}


class Unsupported(ValueError):
    pass


def poly(v):
    return S.Poly(v, X, domain=S.QQ)


def fraction(e):
    """Compile (numerator, denominator, extra domain factor), without cancellation."""
    if e == X or e.is_Rational:
        return poly(e), ONE, ONE
    if e.is_Add:
        n, d, h = ZERO, ONE, ONE
        for part in e.args:
            a, b, g = fraction(part)
            n, d, h = n * b + a * d, d * b, h * g
        return n, d, h
    if e.is_Mul:
        vals = list(zip(*(fraction(p) for p in e.args), strict=True))
        return tuple(prod(v, start=ONE) for v in vals)
    if e.is_Pow and e.exp.is_Integer and abs(e.exp) <= 32:
        n, d, h = fraction(e.base)
        k = int(e.exp)
        if k < 0:
            return d ** (-k), n ** (-k), h * d
        return n**k, d**k, h * d
    raise Unsupported(f"not rational arithmetic: {e}")


def q(r):
    return arb(fmpq(int(r.p), int(r.q)))


def real_endpoint_ball(e):
    if e.is_Rational:
        return q(e)
    if e.is_Add:
        return sum(map(real_endpoint_ball, e.args), arb(0))
    if e.is_Mul:
        return prod(map(real_endpoint_ball, e.args), start=arb(1))
    if e.is_Pow and e.exp.is_Rational:
        a = real_endpoint_ball(e.base)
        if e.exp.q == 1:
            return a ** int(e.exp)
        if a > 0:
            return a.root(int(e.exp.q)) ** int(e.exp.p)
    raise Unsupported(f"unsupported algebraic endpoint: {e}")


class Partition:
    def __init__(self):
        self.cuts = set()
        self.ends = {}

    def add(self, p):
        if p.degree() > 96:
            raise Unsupported("single boundary degree budget")
        if p.degree() > 0:
            self.cuts.add(p.sqf_part().monic())
        return p

    def endpoint(self, e):
        if e in (-S.oo, S.oo):
            return lambda c: 1 if e == -S.oo else -1
        if e not in self.ends:
            if e.is_Rational:
                p = poly(X - e)
                enclosure = q(e)
            elif isinstance(e, S.CRootOf):
                t = e.poly.gen
                p = poly(e.poly.as_expr().xreplace({t: X}))
                # Real roots are ordered first in CRootOf; no numerical match.
                enclosure = int(e.index)
            else:
                enclosure = real_endpoint_ball(e)
                p = poly(S.minpoly(e, X))
            self.ends[e] = (self.add(p).sqf_part().monic(), enclosure)
        return lambda c: (c[0] > self.positions[e]) - (c[0] < self.positions[e])

    def region(self, tree):
        tag, *args = tree
        if tag == "const":
            return lambda _c: args[0]
        if tag == "rel":
            op, lhs, rhs = args
            if (
                lhs == X
                and not rhs.is_Rational
                and (not rhs.free_symbols or isinstance(rhs, S.CRootOf))
            ):
                locate = self.endpoint(rhs)
                return lambda c: REL[op](locate(c), 0)
            if (
                rhs == X
                and not lhs.is_Rational
                and (not lhs.free_symbols or isinstance(lhs, S.CRootOf))
            ):
                locate = self.endpoint(lhs)
                return lambda c: REL[op](-locate(c), 0)
            a, b, h = fraction(lhs)
            c, d, i = fraction(rhs)
            n, den = self.add(a * d - c * b), self.add(b * d)
            holes = self.add(h * i)

            def relation(cell):
                s = self.sign(den, cell)
                if not s or not self.sign(holes, cell):
                    return None
                return REL[op](s * self.sign(n, cell), 0)

            return relation
        if tag == "interval":
            lo, hi = map(self.endpoint, args[:2])
            lop, hip = args[2:]
            return lambda c: (
                (lo(c) > 0 if lop else lo(c) >= 0)
                and (hi(c) < 0 if hip else hi(c) <= 0)
            )
        if tag == "points":
            positions = [self.endpoint(e) for e in args]
            return lambda c: any(p(c) == 0 for p in positions)
        parts = [self.region(p) for p in args]

        def boolean(c):
            vals = [p(c) for p in parts]
            if None in vals:
                return None
            if tag == "or":
                return any(vals)
            if tag == "and":
                return all(vals)
            if tag == "diff":
                return vals[0] and not vals[1]
            if tag == "xor":
                return sum(vals) % 2 == 1
            if tag == "not":
                return not vals[0]
            raise Unsupported(tag)

        return boolean

    def cells(self):
        if sum(p.degree() for p in self.cuts) > 96:
            raise Unsupported("boundary degree budget")
        p = prod(sorted(self.cuts, key=str), start=ONE).sqf_part()
        roots = [r for r, _ in p.intervals(eps=S.Rational(1, 2**48))]
        # The routine may return intervals with a shared rational bound.
        # Refine such isolators until every open cell admits a rational sample.
        eps = S.Rational(1, 2**48)
        for _ in range(8):
            if all(b < c for (_, b), (c, _) in itertools.pairwise(roots)):
                break
            eps **= 2
            roots = [r for r, _ in p.intervals(eps=eps)]
        else:
            raise Unsupported("could not separate real root isolators")
        self.positions = {}
        for e, (f, enclosure) in self.ends.items():
            indices = [i for i, (a, b) in enumerate(roots) if f.count_roots(a, b)]
            if isinstance(enclosure, int):
                if enclosure >= len(indices):
                    raise Unsupported("nonreal CRootOf")
                indices = [indices[enclosure]]
            else:
                indices = [
                    i
                    for i in indices
                    if not (enclosure < q(roots[i][0]) or enclosure > q(roots[i][1]))
                ]
            if len(indices) != 1:
                raise Unsupported(f"could not locate {e} in exact partition")
            self.positions[e] = 2 * indices[0] + 1
        self.gcd = cache(p.gcd)
        # (ordered cell ID, rational lower and upper bounds, is a boundary)
        if not roots:
            yield (0, S.S.Zero, S.S.Zero, False)
            return
        sample = roots[0][0] - 1
        yield (0, sample, sample, False)
        for i, (lo, hi) in enumerate(roots):
            yield (2 * i + 1, lo, hi, True)
            sample = (hi + roots[i + 1][0]) / 2 if i + 1 < len(roots) else hi + 1
            yield (2 * i + 2, sample, sample, False)

    def sign(self, p, cell):
        _, a, b, at_root = cell
        if not p:
            return 0
        if at_root and a != b and self.gcd(p).count_roots(a, b):
            return 0
        v = p.eval((a + b) / 2)
        return 0 if not v else 1 if v > 0 else -1


def check(source, result):
    """Return a complete proof or an exact sample/isolating-interval witness."""
    with ctx.workprec(192):
        p = Partition()
        lhs, rhs = p.region(source), p.region(result)
        count = 0
        for cell in p.cells():
            want, got = lhs(cell) is True, rhs(cell) is True
            if want != got:
                _, a, b, root = cell
                pt = str(a) if a == b else f"isolated root in ({a}, {b})"
                return (
                    "wrong",
                    f"{pt} ({'boundary' if root else 'open cell'}): input={lhs(cell)}, output={rhs(cell)}",
                )
            count += 1
    return "exact", f"{count} real sign/order cells including boundaries and poles"
