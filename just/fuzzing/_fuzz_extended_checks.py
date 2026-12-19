"""Bounded proof obligations for the extended mathematical fuzzer.

All spot checks are on the returned candidate, not a second producer run.
A neighboring value alone never refutes a limit or proves convergence.
"""

from fractions import Fraction as Q
from math import factorial, prod

from just.fuzzing._fuzz_algebra_checks import OPS as ALGEBRA

MATRIX = {
    "MatrixBase.inv",
    "MatrixBase.rank",
    "MatrixBase.rref",
    "MatrixBase.eigenvals",
    "MatrixBase.eigenvects",
}
EXTENDED = (
    MATRIX
    | ALGEBRA
    | {
        "limit",
        "series",
        "summation",
        "product",
        "solveset",
        "solve_univariate_inequality",
        "reduce_inequalities",
    }
)


def good(points=False):
    return {"kind": "certified-at-points" if points else "proven-by-exact-check"}


def unknown(reason):
    return {"kind": "unknown", "reason": reason, "stage": "checker"}


def bad(name, **witness):
    return {"kind": "refuted", "obligation": name, "counterexample": witness}


def rational(e):
    if type(e) is int:
        return Q(e)
    if getattr(e, "is_Rational", False) is True:
        q = Q(int(e.p), int(e.q))
        if max(q.numerator.bit_length(), q.denominator.bit_length()) <= 4096:
            return q
    raise ValueError("outside bounded rational fragment")


def as_expr(m, q):
    return m.Rational(q.numerator, q.denominator)


def scalar(m, lhs, rhs, obligation, **witness):
    from just.fuzzing._checker_ops import certified_sign

    if lhs.has(m.Float) or rhs.has(m.Float):
        return unknown("inexact scalar comparison")
    if rhs in (m.oo, -m.oo) and lhs.is_finite is True:
        return bad(obligation, expected=lhs, returned=rhs, **witness)
    if lhs == rhs and lhs.is_finite is not False:
        return good()
    try:
        a, b = rational(lhs), rational(rhs)
    except ValueError:
        if (
            lhs.free_symbols
            or rhs.free_symbols
            or lhs.is_finite is False
            or rhs.is_finite is False
        ):
            return unknown("not a closed finite scalar comparison")
        # No algebraic cancellation before the certified evaluator sees operands.
        delta = m.Add(lhs, m.Mul(-1, rhs, evaluate=False), evaluate=False)
        sign = certified_sign(delta, oriented=False, max_bits=256)
        if sign["sign"] == "zero-excluded":
            return bad(
                obligation, expected=lhs, returned=rhs, certificate=sign, **witness
            )
        return unknown("closed difference not separated from zero")
    return (
        good()
        if a == b
        else bad(obligation, expected=str(a), returned=str(b), **witness)
    )


def regular(m, e, x, a):
    # Whitelist analytic heads and guard poles of integer powers at the center.
    if e == x or getattr(e, "is_Rational", False) is True:
        return True
    if e in (m.pi, m.E):
        return True
    if e.func in (m.Add, m.Mul, m.sin, m.cos, m.exp, m.erf, m.erfi):
        return all(regular(m, c, x, a) for c in e.args)
    if e.func == m.Pow and e.exp.is_Integer and abs(e.exp) <= 64:
        return regular(m, e.base, x, a) and (
            e.exp >= 0 or e.base.subs(x, a).is_zero is False
        )
    if e.func == m.log:
        return regular(m, e.args[0], x, a) and e.args[0].subs(x, a).is_positive is True
    return False


def local(m, op, e, args, kw, got):
    x = args[0] if args else kw.get("x")
    if x is None and len(e.free_symbols) == 1:
        x = next(iter(e.free_symbols))
    a = args[1] if len(args) > 1 else kw.get("x0", m.S.Zero)
    a = m.sympify(a)
    if (
        not isinstance(x, m.Symbol)
        or e.free_symbols - {x}
        or not a.is_Rational
        or m.count_ops(e) > 80
    ):
        return unknown("outside bounded local germ fragment")
    if op == "limit":
        if regular(m, e, x, a):
            return scalar(m, e.subs(x, a), got, "limit-regular-value", at=a)
        num, den = e.as_numer_denom()
        if not all(regular(m, t, x, a) for t in (num, den)):
            return unknown("no analytic quotient certificate")

        # Taylor valuation by successive exact derivatives, including a
        # removable 0/0 singularity or a directed pole.
        def leading(t):
            for k in range(7):
                v = t.subs(x, a)
                if v.is_zero is False:
                    return k, v / factorial(k)
                if v.is_zero is not True:
                    break
                t = t.diff(x)
            return None

        p, q = leading(num), leading(den)
        if p is None or q is None:
            return unknown("Taylor leading term not established")
        degree, c = p[0] - q[0], p[1] / q[1]
        if degree >= 0:
            return scalar(m, m.S.Zero if degree else c, got, "limit-quotient-jet", at=a)
        direction = args[2] if len(args) > 2 else kw.get("dir", "+")
        if direction not in ("+", "-") and not (direction == "+-" and degree % 2 == 0):
            return unknown("two-sided or unsupported directed pole")
        if direction == "-" and degree % 2:
            c = -c
        expected = m.oo if c.is_positive else -m.oo if c.is_negative else None
        if expected is None:
            return unknown("unknown leading coefficient sign")
        return (
            good()
            if got == expected
            else bad("limit-directed-pole", expected=expected, returned=got, at=a)
        )
    n = args[2] if len(args) > 2 else kw.get("n", 6)
    if not m.sympify(n).is_Integer or not 0 < n <= 9 or not regular(m, e, x, a):
        return unknown("outside bounded Taylor fragment")
    poly = got.removeO()
    t = m.Dummy("jet")
    if not poly.xreplace({x: t + a}).is_polynomial(t):
        return unknown("not a polynomial Taylor candidate")
    order = got.getO()
    # Only claim the requested jet, not any stronger remainder.
    if order is not None and order != m.Order((x - a) ** int(n), (x, a)):
        return unknown("unsupported remainder claim")
    undecided = None
    for k in range(int(n)):
        row = scalar(
            m,
            e.subs(x, a) / factorial(k),
            poly.subs(x, a) / factorial(k),
            "series-coefficient",
            degree=k,
            at=a,
        )
        if row["kind"] == "refuted":
            return row
        if row["kind"] == "unknown":
            undecided = row
        e, poly = e.diff(x), poly.diff(x)
    return undecided or good()


def finite_fold(m, op, e, args, got):
    if (
        len(args) != 1
        or not isinstance(args[0], (list, tuple, m.Tuple))
        or len(args[0]) != 3
    ):
        return unknown("not one finite index range")
    x, lo, hi = args[0]
    if not isinstance(x, m.Symbol):
        return unknown("not a symbolic index")
    params = set(m.sympify(lo).free_symbols) | set(m.sympify(hi).free_symbols)
    if x in params:
        return unknown("index occurs in its own bounds")
    if len(params) > 1 or (e.free_symbols | got.free_symbols) - ({x} | params):
        return unknown("outside finite fold parameter fragment")
    checked = 0
    for k in (0, 1, 2, 4, 7, 10) if params else (0,):
        env = {p: m.Integer(k) for p in params}
        if any(
            p.is_positive is True
            and k == 0
            or p.is_negative is True
            or p.is_nonzero is True
            and k == 0
            for p in params
        ):
            continue
        # Restrict sampled assumptions to the usual index domains.
        if any(
            any(
                name
                not in {
                    "integer",
                    "positive",
                    "nonnegative",
                    "nonzero",
                    "real",
                    "commutative",
                }
                or not truth
                for name, truth in p._assumptions_orig.items()
            )
            for p in params
        ):
            return unknown("unsupported bound assumptions")
        a, b = (rational(m.sympify(v).xreplace(env)) for v in (lo, hi))
        if a.denominator != 1 or b.denominator != 1 or not 0 <= b - a + 1 <= 64:
            continue
        terms = [
            rational(e.xreplace(env | {x: m.Integer(i)}))
            for i in range(int(a), int(b) + 1)
        ]
        expected = sum(terms, Q(0)) if op == "summation" else prod(terms, start=Q(1))
        actual = rational(got.xreplace(env))
        if actual != expected:
            return bad(
                "finite-" + op,
                substitutions=env,
                expected=str(expected),
                returned=str(actual),
            )
        checked += 1
    return good(bool(params)) if checked else unknown("no bounded exact partial folds")


def eliminate(rows):
    a = [r[:] for r in rows]
    rank = 0
    det = Q(1)
    for j in range(len(a[0]) if a else 0):
        pivot = next((i for i in range(rank, len(a)) if a[i][j]), None)
        if pivot is None:
            continue
        if pivot != rank:
            a[pivot], a[rank] = a[rank], a[pivot]
            det = -det
        p = a[rank][j]
        det *= p
        for i in range(rank + 1, len(a)):
            q = a[i][j] / p
            a[i] = [v - q * w for v, w in zip(a[i], a[rank], strict=True)]
        rank += 1
    return rank, det if rank == len(a) else Q(0)


def matrix(m, op, inp, got):
    def rows(a):
        if (
            not isinstance(a, m.MatrixBase)
            or not 1 <= a.rows <= 8
            or not 1 <= a.cols <= 8
        ):
            raise ValueError("not a bounded explicit matrix")
        return [[rational(a[i, j]) for j in range(a.cols)] for i in range(a.rows)]

    a = rows(inp)
    n = len(a)
    if op == "rref":
        if not isinstance(got, (tuple, list, m.Tuple)) or len(got) != 2:
            return unknown("not an RREF with pivot indices")
        reduced, pivot_indices = got
        b = rows(reduced)
        pivots = []
        for j in range(len(a[0])):
            k = len(pivots)
            source = next((i for i in range(k, n) if a[i][j]), None)
            if source is None:
                continue
            pivot = a[source][j]
            a[k], a[source] = a[source], a[k]
            a[k] = [v / pivot for v in a[k]]
            for i in range(n):
                if i != k and (q := a[i][j]):
                    a[i] = [v - q * u for v, u in zip(a[i], a[k], strict=True)]
            pivots.append(j)
        if a != b or tuple(pivots) != tuple(rational(v) for v in pivot_indices):
            return bad(
                "matrix-rref",
                expected_pivots=pivots,
                returned_pivots=pivot_indices,
                expected=[[str(v) for v in row] for row in a],
                returned=reduced,
            )
        return good()
    if op == "rank":
        expected = eliminate(a)[0]
        return (
            good()
            if rational(got) == expected
            else bad("matrix-rank", expected=expected, returned=got)
        )
    if n != len(a[0]):
        return unknown("not a square matrix")
    if op == "inv":
        b = rows(got)
        if len(b) != n or len(b[0]) != n:
            return bad("inverse-shape", expected=(n, n), returned=got.shape)
        for i in range(n):
            for j in range(n):
                c = sum(a[i][k] * b[k][j] for k in range(n))
                if c != (i == j):
                    return bad(
                        "inverse-residual",
                        entry=(i, j),
                        expected=int(i == j),
                        returned=str(c),
                    )
        return good()
    if op == "eigenvects":
        eig = [(r, mult) for r, mult, _ in got]
        for r, _, vectors in got:
            r = rational(r)
            basis = []
            for v in vectors:
                col = rows(v)
                if len(col) != n or len(col[0]) != 1:
                    return bad("eigenvector-shape", returned=v.shape)
                b = [row[0] for row in col]
                basis.append(b)
                if not any(b) or any(
                    sum(w * z for w, z in zip(row, b, strict=True)) != r * b[i]
                    for i, row in enumerate(a)
                ):
                    return bad("eigenvector-residual", eigenvalue=str(r), vector=v)
            if basis and eliminate(basis)[0] != len(basis):
                return bad("eigenvector-dependence", eigenvalue=str(r), vectors=vectors)
            # An empty list can be an unsupported eigenspace; do not certify it.
            if not basis:
                return unknown("empty eigenvector basis")
    else:
        eig = list(got.items()) if isinstance(got, dict) else [(r, 1) for r in got]
    roots = [(rational(r), rational(mult)) for r, mult in eig]
    if (
        any(k.denominator != 1 or k <= 0 for _, k in roots)
        or sum(k for _, k in roots) != n
    ):
        return bad("eigenvalue-multiplicity", order=n, returned=got)
    # Two degree-n polynomials coincide iff they agree at n+1 points.
    for t in range(n + 1):
        expected = eliminate(
            [
                [Q(t) * (i == j) - v for j, v in enumerate(row)]
                for i, row in enumerate(a)
            ]
        )[1]
        actual = prod((t - r) ** int(k) for r, k in roots)
        if expected != actual:
            return bad(
                "characteristic-polynomial",
                at=t,
                expected=str(expected),
                returned=str(actual),
            )
    return good()


def set_check(m, op, inp, args, kw, got):
    x = args[0] if args else kw.get("symbol", kw.get("gen"))
    if isinstance(x, (tuple, list, m.Tuple)) and len(x) == 1:
        x = x[0]
    clauses = list(inp) if isinstance(inp, (tuple, list, m.Tuple)) else [inp]
    if x is None:
        symbols = set().union(*(e.free_symbols for e in clauses))
        if len(symbols) == 1:
            x = next(iter(symbols))
    if not isinstance(x, m.Symbol) or not all(e.free_symbols <= {x} for e in clauses):
        return unknown("not one scalar real predicate")
    if op == "solveset" and not isinstance(inp, (m.Rel, m.logic.boolalg.BooleanAtom)):
        clauses = [m.Eq(inp, 0, evaluate=False)]
    domain = args[1] if len(args) > 1 else kw.get("domain", m.S.Reals)
    if op == "reduce_inequalities":
        domain = m.S.Reals
    # This API explicitly returns one period for trigonometric inequalities.
    # Do not test its finite representative as a globally complete set.
    if op in ("solve_univariate_inequality", "reduce_inequalities") and any(
        e.has(m.sin, m.cos, m.tan, m.cot, m.sec, m.csc) for e in clauses
    ):
        return unknown("periodic inequality representative")

    def member(s, p):
        if s in (m.S.Reals, m.S.Complexes):
            return True
        if s == m.S.EmptySet:
            return False
        if isinstance(s, m.Interval):
            return (
                s.start == -m.oo
                or p > rational(s.start)
                or (p == rational(s.start) and not s.left_open)
            ) and (
                s.end == m.oo
                or p < rational(s.end)
                or (p == rational(s.end) and not s.right_open)
            )
        if isinstance(s, m.FiniteSet):
            return p in {rational(v) for v in s}
        if isinstance(s, m.Union):
            return any(member(t, p) for t in s.args)
        raise ValueError("unsupported set carrier")

    def truth(e, p):
        from just.fuzzing._checker_ops import certified_sign

        if e in (m.S.true, m.S.false):
            return e == m.S.true
        if e.func in (m.And, m.Or):
            vals = [truth(t, p) for t in e.args]
            return (all if e.func == m.And else any)(vals)
        if not isinstance(e, m.Rel):
            raise TypeError("not a scalar relation")
        val = as_expr(m, p)
        l, r = (t.xreplace({x: val}) for t in (e.lhs, e.rhs))
        try:
            lo, hi = rational(l), rational(r)
            sign = (lo > hi) - (lo < hi)
        except ValueError:
            if l in (m.oo, -m.oo) and r.is_finite is True:
                sign = 1 if l == m.oo else -1
            elif r in (m.oo, -m.oo) and l.is_finite is True:
                sign = -1 if r == m.oo else 1
            else:
                delta = m.Add(l, m.Mul(-1, r, evaluate=False), evaluate=False)
                status = certified_sign(delta, max_bits=256)["sign"]
                if status not in ("positive", "negative"):
                    raise ValueError("predicate sign not separated") from None
                sign = 1 if status == "positive" else -1
        return {
            "==": sign == 0,
            "!=": sign != 0,
            "<": sign < 0,
            "<=": sign <= 0,
            ">": sign > 0,
            ">=": sign >= 0,
        }[e.rel_op]

    # Probe the claimed boundaries, exact endpoints, and fixed independent samples.
    points = {Q(i, 2) for i in range(-12, 13)}
    atom_types = (m.Interval, m.FiniteSet, m.Rel)
    for source in [got, *clauses, domain]:
        for b in sorted(source.atoms(*atom_types), key=str)[:32]:
            for t in b.args[:2] if isinstance(b, m.Interval) else b.args:
                try:
                    q = rational(t)
                except ValueError:
                    continue
                points.update((q, q - Q(1, 16), q + Q(1, 16)))
    checked = 0
    for p in sorted(points):
        try:
            # An assumed solving symbol may have a restricted domain.
            if any(
                name
                not in {
                    "real",
                    "commutative",
                    "integer",
                    "positive",
                    "negative",
                    "nonnegative",
                    "nonpositive",
                    "nonzero",
                }
                or not val
                for name, val in x._assumptions_orig.items()
            ):
                return unknown("unsupported solving symbol assumptions")
            if (
                (x.is_integer is True and p.denominator != 1)
                or (x.is_positive is True and p <= 0)
                or (x.is_negative is True and p >= 0)
                or (x.is_nonnegative is True and p < 0)
                or (x.is_nonpositive is True and p > 0)
                or (x.is_nonzero is True and p == 0)
            ):
                continue
            expected = member(domain, p) and all(truth(e, p) for e in clauses)
            actual = member(got, p) if isinstance(got, m.Set) else truth(got, p)
        except ValueError:
            continue
        if expected != actual:
            return bad(
                "real-set-membership", at=str(p), expected=expected, returned=actual
            )
        checked += 1
    return good(True) if checked else unknown("no decidable real membership points")


def check(m, op, inp, args, kw, got):
    if op in ALGEBRA:
        from just.fuzzing._fuzz_algebra_checks import check as algebra_check

        return algebra_check(m, op, inp, args, kw, got)
    if op == "MatrixBase.rref" and (args or kw):
        return unknown("not default exact RREF")
    if op in MATRIX:
        return matrix(m, op.rsplit(".", 1)[1], inp, got)
    if op in ("limit", "series"):
        return local(m, op, inp, args, kw, m.sympify(got))
    if op in ("summation", "product"):
        return finite_fold(m, op, inp, args, m.sympify(got))
    return set_check(m, op, inp, args, kw, got)
