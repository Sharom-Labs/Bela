"""Differential replay over independently parsed, immutable input descriptors."""

import random
from dataclasses import dataclass, field
from itertools import combinations

import sympy as S
from cert import Unsupported, count, denom, exact_domain, zero


@dataclass(frozen=True)
class Case:
    id: str
    fn: str
    eq: str | tuple[str, ...]
    vars: str = "x"
    real: bool = False
    facts: dict = field(default_factory=dict)
    source: str = "seed"
    kwargs: dict = field(default_factory=dict)

    def input(self, m):
        vs = tuple(m.Symbol(v, **self.facts.get(v, {})) for v in self.vars.split())
        ns = dict(vars(m), **{str(v): v for v in vs})
        # All descriptors are checked-in Python expressions (no external input).
        equations = tuple(
            m.sympify(eval(e, ns))
            for e in ((self.eq,) if isinstance(self.eq, str) else self.eq)
        )
        return equations, vs

    def run(self, m):
        fs, vs = self.input(m)
        if self.fn == "solveset":
            return m.solveset(
                fs[0],
                vs[0],
                domain=m.S.Reals if self.real else m.S.Complexes,
                **self.kwargs,
            )
        if self.fn == "roots":
            return m.roots(fs[0], vs[0], **self.kwargs)
        if self.fn == "solve" and isinstance(self.eq, str):
            return m.solve(fs[0], vs[0], **self.kwargs)
        return getattr(m, self.fn)(list(fs), vs, **self.kwargs)


def rows(case, m, raw):
    def one(v):
        if m is S:
            return v
        return S.sympify(
            m.srepr(v), locals={"CRootOf": S.CRootOf, "ComplexRootOf": S.CRootOf}
        )

    if case.fn == "roots":
        return [((one(r),), int(n)) for r, n in raw.items()]
    if case.fn == "solve" and isinstance(case.eq, str):
        return [((one(r),), None) for r in raw]
    if case.fn == "solve":
        _, vs = case.input(m)
        return [
            (tuple(one(row[v]) if v in row else one(v) for v in vs), None)
            for row in raw
        ]
    if raw == m.S.EmptySet:
        return []
    output = one(raw)
    if not isinstance(output, S.FiniteSet):
        raise Unsupported(f"non-enumerated result: {type(output).__name__}")
    return [(((r,) if case.fn == "solveset" else tuple(r)), None) for r in output]


def principal_kind(f, x):
    """Shape certificate for monic affine two-log and third-power equations."""
    a, b = f.as_independent(x, as_Add=True)
    if (
        a == 0
        and b.is_Add
        and len(b.args) == 2
        and all(g.func == S.log for g in b.args)
    ):
        offsets = [g.args[0].expand() - x for g in b.args]
        if all(k.is_Rational for k in offsets) and offsets[0] != offsets[1]:
            return "centered-log" if sum(offsets) == 0 else "offset-log", 1
    if b.is_Pow and b.exp in (S.Rational(1, 3), S.Rational(2, 3)):
        offset = b.base.expand() - x
        if offset.is_Rational and a.is_Rational:
            if b.exp == S.Rational(1, 3) and a > 0:
                return "cube-root", 0
            if b.exp == S.Rational(2, 3) and a < 0:
                return "two-thirds", 1
    return None


def nonpolynomial_count(f, x):
    branch = principal_kind(f, x)
    if branch is not None:
        # Logs: exponentiating gives two real quadratic candidates with
        # both arguments positive or both negative; only the positive pair
        # has imaginary part zero. Third powers: the argument is restricted
        # to the principal sector, which contains one or neither target ray.
        return branch[1]
    constant, dependent = f.as_independent(x, as_Add=True)
    target = -constant
    while dependent.is_Pow and dependent.exp == S.S.Half and target.is_positive:
        offset, dependent = dependent.base.as_independent(x, as_Add=True)
        target = target**2 - offset
        if (dependent.expand() - x).is_Rational and target.is_Rational:
            # Each squaring above was invertible at a positive target.
            return 1
    if f.func == S.Piecewise:
        roots = set()
        for branch, condition in f.args:
            p = S.Poly(branch, x, domain=S.QQ)
            if p.degree() != 1:
                raise Unsupported("not a finite affine piecewise equation")
            a, b = p.all_coeffs()
            q = -b / a
            if f.xreplace({x: q}).is_zero is True:
                roots.add(q)
            elif f.xreplace({x: q}).is_zero is not False:
                raise Unsupported("undecided piecewise candidate")
        return len(roots)
    return None


def expected(case, fs, vs):
    if len(vs) == 1 and case.facts == {str(vs[0]): {"positive": True}}:
        x = vs[0]
        if denom(fs[0]):
            raise Unsupported("positive rational function count not implemented")
        p = S.Poly(fs[0], x, domain=S.QQ).sqf_part()
        if p.is_zero:
            raise Unsupported("identically zero polynomial")
        return int(p.count_roots(0, S.oo)) - int(p.eval(0) == 0)
    if any(set(f) - {"real"} or not all(f.values()) for f in case.facts.values()):
        raise Unsupported("root count with non-realness assumptions")
    q = {v for v in vs if case.facts.get(str(v), {}).get("real")}
    if q and len(q) != len(vs):
        raise Unsupported("mixed real/complex coordinates")
    if len(vs) == 1 and case.fn in ("solve", "solveset"):
        n = nonpolynomial_count(fs[0], vs[0])
        if n is not None:
            return n
    return count(fs, vs, case.real or bool(q))


def check(case, candidates, n):
    fs, vs = case.input(S)
    if any(isinstance(f, S.Equality) for f in fs):
        fs = tuple(
            S.Add(f.lhs, -f.rhs, evaluate=False) if isinstance(f, S.Equality) else f
            for f in fs
        )
    if any(f.has(S.Float) for f in fs):
        raise Unsupported("inexact input; exact residual not established")
    bad = set().union(*(denom(f) for f in fs))
    unknown = []
    for point, mult in candidates:
        if len(point) != len(vs):
            return "wrong", f"wrong point dimension: {point}"
        sub = dict(zip(vs, point, strict=True))
        for v, r in sub.items():
            if not isinstance(r, S.Expr) or r.is_finite is False:
                return "wrong", f"nonfinite or non-scalar point: {point}"
            if r.has(S.Float):
                raise Unsupported("inexact candidate; exact residual not established")
            constraints = case.facts.get(str(v), {}) | (
                {"real": True} if case.real else {}
            )
            predicates = exact_domain(r, constraints)
            if False in predicates:
                return "wrong", f"outside domain: {point}"
            if None in predicates or r.is_finite is not True:
                unknown.append(f"domain: {point}")
            for base in denom(r):
                if zero(base) is not False:
                    unknown.append(
                        f"output pole or unchecked output denominator: {base}"
                    )
        for b in bad:
            truth = zero(b.xreplace(sub))
            if truth is True:
                return "wrong", f"input pole at {point}: {b}"
            if truth is None:
                unknown.append(f"possible input pole: {b} at {point}")
        for f in fs:
            r = f.xreplace(sub)
            truth = zero(r)
            if r.has(S.nan, S.zoo, S.oo, -S.oo):
                return "wrong", f"undefined residual {r} at {point}"
            if truth is False:
                return "wrong", f"nonzero residual {r} at {point}"
            if truth is None:
                unknown.append(f"unproved residual {r} at {point}")
        if mult is not None:
            if not (1 <= mult <= S.degree(fs[0], vs[0])):
                return "wrong", f"invalid multiplicity {mult} at {point}"
            truths = [
                zero(S.diff(fs[0], vs[0], i).xreplace(sub)) for i in range(1, mult + 1)
            ]
            if False in truths[:-1] or truths[-1] is True:
                return "wrong", f"wrong multiplicity {mult} at {point}"
            if None in truths:
                unknown.append(f"unproved multiplicity at {point}")
    if n is not None and len(candidates) < n:
        return "missing", f"{len(candidates)} of {n} isolated points"
    for (a, _), (b, _) in combinations(candidates, 2):
        # CRootOf identity = irreducible polynomial + isolation index.
        distinct = [
            x != y
            if isinstance(x, S.CRootOf) and isinstance(y, S.CRootOf)
            else {True: False, False: True, None: None}[zero(x - y)]
            for x, y in zip(a, b, strict=True)
        ]
        if not any(d is True for d in distinct):
            if all(d is False for d in distinct):
                return "wrong", f"duplicate point: {a} and {b}"
            unknown.append(f"distinctness: {a} vs {b}")
    if unknown:
        return "unverified", unknown[0]
    if n is None:
        return (
            ("sound-only", "all listed residuals proved, no finite count")
            if candidates
            else ("unverified", "empty output and no finite count")
        )
    if len(candidates) != n:
        return "wrong", f"{len(candidates)} distinct points but only {n} isolated"
    return "checked", f"{n} distinct points and all original residuals zero"


def generator(seed):
    r = random.Random(seed)

    def scalars():
        for i in range(8):
            a, b, c = r.sample(range(-7, 8), 3)
            d = r.randrange(1, 7)
            yield f"q{i}", f"(x-({a}))**2*(x-({b}))*(x-({c}))"
            yield f"i{i}", f"(x-({a}))*((x-({b}))**2+{d})"
        for i in range(6):
            a, b = r.sample(range(-7, 8), 2)
            yield (
                f"hole{i}",
                f"Mul((x-({a}))*(x-({b})), Pow(x-({a}),-1,evaluate=False), evaluate=False)",
            )

    for name, f in scalars():
        yield Case(f"solve-{name}", "solve", f)
        yield Case(f"setC-{name}", "solveset", f)
        yield Case(f"setR-{name}", "solveset", f, real=True)
        if not name.startswith("hole"):
            yield Case(f"roots-{name}", "roots", f)
    for i in range(12):
        a, b, c = r.sample(range(-7, 8), 3)
        fs = [f"(y-({a}))*(y-({b}))", f"x-{c}*y-y**2"]
        if i % 3 == 0:
            fs[0] = f"(y-({a}))**2+{i + 1}"
        if i % 3 == 1:
            fs[1] = f"(x-({c}))**2-1"
        for op in ("nonlinsolve", "solve"):
            yield Case(
                f"{op}-nl{i}",
                op,
                tuple(fs),
                "x y",
                kwargs={"dict": True} if op == "solve" else {},
            )
        fs = (f"{a}*x+{b}*y-{c}", f"{c}*x-{a}*y+{b}")
        yield Case(f"linear-{i}", "linsolve", fs, "x y")
