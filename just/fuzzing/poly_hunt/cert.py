"""Independent determinant, Euclidean, ideal and isolation certificates."""

from functools import reduce
from itertools import pairwise
from operator import mul

import sympy as S
from sympy.polys.rings import ring


class Decline(ValueError):
    pass


class Wrong(ValueError):
    pass


def require(valid, reason):
    if not valid:
        raise Wrong(reason)


def wire(m, v):
    if isinstance(v, (tuple, list)):
        return [wire(m, x) for x in v]
    if type(v) is int:
        return S.Integer(v)
    if isinstance(v, m.Poly):
        return wire(m, v.as_expr())
    if v.func.__name__ in ("ComplexRootOf", "CRootOf"):
        return (wire(m, v.poly.as_expr()), int(v.index), wire(m, v.eval_rational(n=25)))
    if v.is_Float:
        s, k, e, _ = map(int, v._mpf_)
        return S.Rational((-1) ** s * k) * S.Integer(2) ** e
    if v.is_Add or v.is_Mul:
        return (S.Add if v.is_Add else S.Mul)(*(wire(m, a) for a in v.args))
    if v.is_Pow:
        return S.Pow(*(wire(m, a) for a in v.args))
    if v == m.I:
        return S.I
    if v.is_Rational:
        return S.Rational(int(v.p), int(v.q))
    if v.is_Symbol:
        return S.Symbol(v.name)
    raise Decline(f"unsupported output {m.srepr(v)}")


def determinant(rows, zero, one):
    # Fraction-free subset DP over arbitrary commutative rings, with signs
    # given by the number of selected column indices above the new index.
    basis = {0: one}
    for row in rows:
        nxt = {}
        for mask, value in basis.items():
            for j, entry in enumerate(row):
                if not entry or mask & (1 << j):
                    continue
                term = value * entry
                key = mask | (1 << j)
                nxt[key] = nxt.get(key, zero) + (
                    -term if (mask >> j).bit_count() % 2 else term
                )
        basis = nxt
    return basis.get((1 << len(rows)) - 1, zero)


def degree(f):
    return max((e[0] for e in f), default=-1)


def coeffs(f, lo=0):
    R = f.ring
    return [
        R.from_dict({(0, *e[1:]): c for e, c in f.items() if e[0] == d})
        for d in range(degree(f), lo - 1, -1)
    ]


def subdet(f, g, k):
    R = f.ring
    m, n = degree(f), degree(g)
    if k > min(m, n):
        return R.zero
    if n < 0 or m < 0:
        return R.zero
    width = m + n - k
    mat = []
    for p, count in ((f, n - k), (g, m - k)):
        row = coeffs(p)
        mat.extend(
            [R.zero] * i + row + [R.zero] * (width - i - len(row)) for i in range(count)
        )
    if not mat:
        return R.one
    size = len(mat)
    vals = (
        determinant([r[: size - 1] + [r[width - 1 - j]] for r in mat], R.zero, R.one)
        for j in range(k + 1)
    )
    return sum((v * R.gens[0] ** j for j, v in enumerate(vals)), R.zero)


def derivative(f):
    return f.diff(f.ring.gens[0])


def monic(f):
    return f.quo_ground(f.LC) if f else f


def xgcd(a, b):
    R = a.ring
    s, t, u, v = R.one, R.zero, R.zero, R.one
    while b:
        q, r = a.div(b)
        a, b, s, t, u, v = b, r, u, v, s - q * u, t - q * v
    return monic(a), s.quo_ground(a.LC), t.quo_ground(a.LC)


def sturm(f):
    prev = f
    seq = [prev, derivative(prev)]
    while seq[-1]:
        seq.append(-seq[-2].rem(seq[-1]))
    return seq[:-1]


def sign_changes(signs):
    signs = [x for x in signs if x]
    return sum(a * b < 0 for a, b in pairwise(signs))


def count(f, a, b):
    if a > b:
        a, b = b, a
    d = xgcd(f, derivative(f))[0]
    f = f.exquo(d)
    seq = sturm(f)
    point = lambda p, t: p.evaluate(p.ring.gens[0], t)

    def variation(t):
        if t in (S.oo, -S.oo):
            return sign_changes(
                ((-1) ** degree(p) if t == -S.oo else 1) * p.LC for p in seq
            )
        return sign_changes(point(p, t) for p in seq)

    return variation(a) - variation(b) + (a != -S.oo and not point(f, a))


def approximate(f, z, radius):
    # Rouché on |w|=radius, strict rational triangle inequalities.
    K = S.QQ_I
    z = K.from_sympy(z)
    upper = lambda v: abs(v.x) + abs(v.y)
    lower = lambda v: max(abs(v.x), abs(v.y))
    powers = [K.one]
    for _ in range(degree(f)):
        powers.append(powers[-1] * z)
    from math import comb

    taylor = [
        sum(
            (
                K.convert(c) * comb(k, j) * powers[k - j]
                for (k,), c in f.items()
                if k >= j
            ),
            K.zero,
        )
        for j in range(degree(f) + 1)
    ]
    return lower(taylor[1]) * radius > upper(taylor[0]) + sum(
        upper(t) * radius**j for j, t in enumerate(taylor[2:], 2)
    )


def root_certificate(c, raw, f):
    _, _, read, _, _ = c.inputs(S)
    if c.op == "count_roots":
        expected = count(f, *(read(s) for s in c.extra))
        require(
            raw == expected, f"closed Sturm interval count {expected}, returned {raw}"
        )
        return "closed Sturm count"
    if c.op == "nroots":
        require(len(raw) == degree(f), "list length differs from degree")
        rad = S.QQ(1, 10**17)
        for i, z in enumerate(raw):
            w = S.expand(z)
            require(approximate(f, w, rad), f"no certified 1e-17 root disk at {z}")
            for other in raw[:i]:
                delta = S.QQ_I.from_sympy(S.expand(z - other))
                require(
                    max(abs(delta.x), abs(delta.y)) > 2 * rad,
                    "duplicate/overlapping root disks",
                )
        return "disjoint rational Rouché disks exhaust degree"
    if c.op == "roots":
        x = f.ring.symbols[0]
        z = f.LC * reduce(mul, ((x - r) ** int(k) for r, k in raw), S.S.One)
        require(
            sum(int(k) for _, k in raw) == degree(f),
            "incomplete root multiplicities on split input",
        )
        require(
            S.expand(z - f.as_expr()) == 0,
            "linear factors from returned roots do not reconstruct input",
        )
        return "exact linear factors with multiplicities"
    values = [raw] if c.op == "CRootOf" else raw
    intervals = []
    if any(isinstance(v, tuple) for v in values):
        require(
            len(values) == 1 and count(f, -S.oo, S.oo) == 1, "wrong real root count"
        )
        p, k, mid = values[0]
        q = f.ring.from_expr(p)
        require(k == 0 and not f.rem(q), "wrong indexed defining polynomial")
        a, b = mid - S.Rational(1, 10**22), mid + S.Rational(1, 10**22)
        require(
            count(q, a, b) == count(f, a, b) == 1,
            "indexed interval does not isolate the shared root",
        )
        return "shared defining polynomial and index by Sturm isolation"
    if c.op == "CRootOf":
        require(
            count(f, -S.oo, S.oo) == 1
            and S.expand(f.as_expr().subs(f.ring.symbols[0], raw)) == 0,
            "not the unique real root",
        )
        return "exact value and Sturm index"
    x = f.ring.symbols[0]
    rem = f.as_expr()
    for r in values:
        require(r.is_real is True, "nonreal item in real_roots")
        # Synthetic division in the small real-radical grammar, exact.
        cs = S.Poly(rem, x).all_coeffs()
        vs = [cs[0]]
        for co in cs[1:]:
            vs.append(S.expand(co + r * vs[-1]))
        require(vs[-1] == 0, "false real root or multiplicity")
        rem = sum(v * x**i for i, v in enumerate(reversed(vs[:-1])))
        require(not intervals or r >= intervals[-1], "real_roots out of order")
        intervals.append(r)
    require(count(f, -S.oo, S.oo) == len(set(values)), "missing distinct real root")
    # Generated split real_roots cases leave just a positive quadratic.
    p = f.ring.from_expr(S.expand(rem))
    require(
        count(p, -S.oo, S.oo) == 0 if degree(p) > 0 else bool(p),
        "missing repeated real root",
    )
    return "synthetic division and Sturm exhaustion"


def check(c, raw):
    gens, _, read, src, other = c.inputs(S)
    K = {
        "ZZ": S.ZZ,
        "QQ": S.QQ,
        "sqrt2": S.QQ.algebraic_field(S.sqrt(2)),
        "gaussian": S.QQ_I,
    }.get(c.domain)
    if K is None:
        K = S.GF(int(c.domain[3:]))
    if c.op in ("roots", "real_roots", "CRootOf", "count_roots", "nroots"):
        R, *_ = ring(gens, S.QQ)
        return root_certificate(c, raw, R.from_expr(src))
    R, *_ = ring(gens, K)
    co = R.from_expr
    f, g = co(src), co(other) if other is not None else None
    op = c.op
    if op in ("factor", "sqf", "factor_list", "sqf_list"):
        if op.endswith("_list"):
            unit, items = raw
            require(
                co(unit) * reduce(mul, (co(p) ** int(k) for p, k in items), R.one) == f,
                "listed factors do not reconstruct input",
            )
        else:
            require(co(raw) == f, "factored expression does not reconstruct input")
            items = [
                (part.base, part.exp) if part.is_Pow else (part, 1)
                for part in S.Mul.make_args(raw)
                if part.free_symbols
            ]
        norms = []
        degrees = []
        for p, k in items:
            P = co(p)
            require(
                degree(P) > 0 and int(k) > 0, "invalid non-unit factor or multiplicity"
            )
            norms.append(P)
            degrees.append(int(k))
            if op.startswith("factor"):
                if degree(P) == 1 and coeffs(P)[0].is_ground:
                    continue
                if (
                    len(gens) == 1
                    and degree(P) in (2, 3)
                    and K in (S.ZZ, S.QQ, S.GF(3))
                ):
                    # A primitive quadratic/cubic with a same-degree
                    # reduction and no root modulo 3 is irreducible.
                    F3, z = ring(gens, S.GF(3))
                    red = (
                        F3.from_expr(monic(P).as_expr())
                        if K != S.QQ
                        else F3.from_expr(P.as_expr())
                    )
                    require(
                        degree(red) == degree(P)
                        and all(red.evaluate(z, i) for i in range(3)),
                        "quadratic/cubic lacks the certified irreducible reduction",
                    )
                else:
                    require(False, "expected certified irreducible factor")
        require(
            len(set(degrees)) == len(degrees)
            if op.startswith("sqf")
            else len({p.as_expr() for p in norms}) == len(norms),
            "duplicate multiplicity block or factor",
        )
        if op.startswith("sqf"):
            RF, *_ = ring(gens, K.get_field())
            P = RF.one
            for v in norms:
                P *= RF.from_expr(v.as_expr())
            # The generator is monic up to a scalar in x; the distinct-factors
            # product is square-free iff its gcd with its x derivative is 1.
            require(
                P.gcd(derivative(P)).is_ground,
                "square-free blocks overlap or contain repeats",
            )
        return "exact product and degree/derivative certificate"
    if op in ("div", "rem", "pdiv", "prem"):
        scaled = f
        if op.startswith("p"):
            scaled = f * g.LC ** max(0, degree(f) - degree(g) + 1)
        if op in ("div", "pdiv"):
            q, r = map(co, raw)
        else:
            r = co(raw)
            q = (scaled - r).div(g)[0]
        require(q * g + r == scaled, "division reconstruction failed")
        # A ring remainder may have terms divisible in monomials but not coefficients.
        require(
            not (
                R.term_new(r.LM, r.LC).div(g)[0]
                if r and K == S.ZZ
                else any(R.term_new(e, k).div(g)[0] for e, k in r.items())
            ),
            "reducible remainder term",
        )
        return "division identity and remainder normal form"
    if op in ("gcd", "cofactors", "lcm"):
        RF, *_ = ring(gens, K.get_field())
        a, b = [RF.from_expr(q.as_expr()) for q in (f, g)]
        if len(gens) == 1:
            d, s, t = xgcd(a, b)
            assert s * a + t * b == d
        else:
            # The divisor is constructed as two primitive linear factors
            # with scalar leading coefficients. Test both factors (including
            # coincident factors) by exact quotient in K[x,y].
            d = RF.one
            for text in c.extra:
                h = monic(RF.from_expr(read(text)))
                assert degree(h) == 1 and coeffs(h)[0].is_ground
                if not a.rem(h) and not b.rem(h):
                    a, b, d = a.exquo(h), b.exquo(h), d * h
            a, b = [RF.from_expr(q.as_expr()) for q in (f, g)]
        if K == S.ZZ:
            import math

            d *= math.gcd(*(int(k) for k in [*f.values(), *g.values()]))
        l = d
        if op == "lcm":
            l = (a * b).exquo(d)
            if K != S.ZZ:
                l = monic(l)
            elif l.LC < 0:
                l = -l
        v = co(raw[0] if op == "cofactors" else raw)
        require(
            (
                v.as_expr() == l.as_expr()
                or op == "lcm"
                and K == S.ZZ
                and v.as_expr() == -l.as_expr()
            ),
            f"Bézout-certified {op} target {l.as_expr()}, got {v.as_expr()}",
        )
        if op == "cofactors":
            require(
                v * co(raw[1]) == f and v * co(raw[2]) == g, "wrong returned cofactors"
            )
        return "Bézout in coefficient field, primitive/content check"
    if op == "resultant":
        expected = subdet(f, g, 0)
        require(
            co(raw) == expected,
            f"ordered Sylvester determinant {expected.as_expr()}, got {raw}",
        )
        return "ordered Sylvester determinant"
    if op == "discriminant":
        n = degree(f)
        expected = subdet(f, derivative(f), 0) * (-1) ** (n * (n - 1) // 2)
        require(
            co(raw) * coeffs(f)[0] == expected,
            "derivative Sylvester determinant mismatch",
        )
        return "derivative Sylvester determinant"
    if op == "subresultants":
        if degree(f) < degree(g):
            f, g = g, f
        terms = [f, g]
        for k in range(degree(g) - 1, -1, -1):
            if k >= degree(terms[-1]):
                continue
            p = subdet(f, g, k)
            if p:
                terms.append(p)
        require(
            list(map(co, raw)) == terms,
            f"Sylvester minor sequence {[v.as_expr() for v in terms]}",
        )
        return "Sylvester minors with degree gaps"
    if op == "groebner":
        basis = list(map(co, raw))
        known = list(map(co, map(read, c.extra)))
        require(
            basis and all(p and p.LC == K.one for p in basis), "nonmonic or empty basis"
        )
        for i, p in enumerate(basis):
            require(p.div(basis[:i] + basis[i + 1 :])[1] == p, "basis not reduced")
            for q in basis[:i]:
                lm = tuple(max(a, b) for a, b in zip(p.LM, q.LM, strict=True))
                tp = R.term_new(
                    tuple(a - b for a, b in zip(lm, p.LM, strict=True)), K.one
                )
                tq = R.term_new(
                    tuple(a - b for a, b in zip(lm, q.LM, strict=True)), K.one
                )
                require(
                    not (tp * p - tq * q).div(basis)[1],
                    "S-polynomial has nonzero remainder",
                )
        require(
            all(not p.div(known)[1] for p in basis)
            and all(not p.div(basis)[1] for p in (f, g)),
            "failed two-way ideal membership",
        )
        return "constructed ideal, two-way division and Buchberger criterion"
    raise Decline(op)
