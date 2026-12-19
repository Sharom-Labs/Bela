"""Matrix certificates; no calls to producer operations in the oracle."""

from itertools import combinations, permutations
from math import prod
from random import Random

import sympy as S
from flint import acb, acb_mat, arb, ctx, fmpq

T = S.Dummy("lambda")


class Unknown(ValueError):
    pass


def det(a):
    n = a.rows
    return sum(
        (
            (-1) ** sum(p[i] > p[j] for i in range(n) for j in range(i + 1, n))
            * prod(a[i, p[i]] for i in range(n))
            for p in permutations(range(n))
        ),
        S.S.Zero,
    )


def normalized(e):
    return S.cancel(S.expand(e))


def reduce(a):
    rows = a.tolist()
    pivots = []
    for j in range(a.cols):
        i = len(pivots)
        k = next((r for r in range(i, a.rows) if normalized(rows[r][j]) != 0), None)
        if k is None:
            continue
        rows[k], rows[i] = rows[i], rows[k]
        d = rows[i][j]
        rows[i] = [normalized(x / d) for x in rows[i]]
        for r in range(a.rows):
            if r != i:
                d = rows[r][j]
                rows[r] = [
                    normalized(x - d * y) for x, y in zip(rows[r], rows[i], strict=True)
                ]
        pivots.append(j)
    return S.Matrix(a.rows, a.cols, [x for r in rows for x in r]), tuple(pivots)


def exactify(e):
    if isinstance(e, S.MatrixBase):
        return e.applyfunc(exactify)
    if isinstance(e, (tuple, list)):
        return type(e)(map(exactify, e))
    if isinstance(e, dict):
        return {exactify(k): exactify(v) for k, v in e.items()}
    if isinstance(e, S.Basic):
        return e.xreplace({f: S.Rational(f) for f in e.atoms(S.Float)})
    return e


def ball(e, p):
    if e in p:
        return p[e]
    if e.is_Rational:
        return acb(arb(fmpq(int(e.p), int(e.q))))
    if e == S.I:
        return acb(0, 1)
    if e == S.pi:
        return acb(arb.pi())
    if e.is_Add:
        v = sum((ball(f, p) for f in e.args), acb(0))
    elif e.is_Mul:
        v = prod((ball(f, p) for f in e.args), start=acb(1))
    elif e.is_Pow and e.exp.is_Integer:
        v = ball(e.base, p) ** int(e.exp)
    elif e.is_Pow and e.exp.is_Rational:
        a = ball(e.base, p)
        if a.imag.is_zero() and a.real >= 0:
            v = acb(a.real.root(int(e.exp.q)) ** int(e.exp.p))
        elif e.exp == S.S.Half:
            v = a.sqrt()
        else:
            v = (a.log() * ball(e.exp, p)).exp()
    elif e.func in (
        S.Abs,
        S.conjugate,
        S.adjoint,
        S.exp,
        S.log,
        S.re,
        S.im,
        S.sin,
        S.cos,
    ):
        a = ball(e.args[0], p)
        v = {
            S.Abs: lambda: acb(abs(a)),
            S.conjugate: a.conjugate,
            S.adjoint: a.conjugate,
            S.exp: a.exp,
            S.log: a.log,
            S.sin: a.sin,
            S.cos: a.cos,
            S.re: lambda: acb(a.real),
            S.im: lambda: acb(a.imag),
        }[e.func]()
    else:
        raise Unknown(f"no ball evaluator for {e.func}")
    if not v.is_finite():
        raise Unknown("nonfinite ball")
    return v


def samples(a):
    xs = sorted(a.free_symbols, key=str)
    r = Random(829)
    for i in range(8 if xs else 1):
        p = {}
        for x in xs:
            real = r.randint(1, 8)
            if x.is_positive:
                p[x] = acb(real)
            elif x.is_negative:
                p[x] = acb(-real)
            elif x.is_real or x.is_integer:
                p[x] = acb((-1) ** i * real)
            else:
                p[x] = acb(real, (-1) ** i * r.randint(1, 4))
        yield p


def constraints(op, a, z):
    """Residual pairs and algebraic invariants for exact results."""
    n, m = a.shape
    eq = []

    def pair(u, v):
        if isinstance(u, S.MatrixBase):
            if not isinstance(v, S.MatrixBase) or u.shape != v.shape:
                raise AssertionError(
                    f"matrix shape: {u.shape} vs {getattr(v, 'shape', None)}"
                )
            eq.extend(zip(u, v, strict=True))
        else:
            eq.append((S.sympify(u), S.sympify(v)))

    def require(ok, msg):
        if not ok:
            raise AssertionError(msg)

    def rank(u):
        return len(reduce(u)[1])

    if op == "det":
        pair(z, det(a))
    elif op == "inv":
        pair(a * z, S.eye(n))
    elif op == "rank":
        require(z == rank(a), "exact elimination rank differs")
    elif op == "rref":
        r, pivots = reduce(a)
        require(tuple(z[1]) == pivots, "pivot columns differ from exact elimination")
        pair(z[0], r)
    elif op in ("nullspace", "columnspace"):
        r, pivots = reduce(a)
        k = m - len(pivots) if op == "nullspace" else len(pivots)
        require(len(z) == k, "basis cardinality differs from exact rank")
        if k:
            b = S.Matrix.hstack(*z)
            if op == "nullspace":
                pair(a * b, S.zeros(n, k))
                require(rank(b) == k, "dependent nullspace vectors")
            else:
                require(
                    rank(b) == k and rank(b.row_join(a)) == k, "column span differs"
                )
    elif op in ("charpoly", "eigenvals", "eigenvects", "singular_values"):
        if op == "singular_values":
            require(len(z) == m, "singular value count differs")
            if any(v.is_negative for v in z):
                raise AssertionError("negative singular value")
            a = a.H * a
            n = m
        expected = det(T * S.eye(n) - a)
        if op == "charpoly":
            actual = sum(c * T ** (n - i) for i, c in enumerate(z))
            require(len(z) == n + 1, "characteristic degree differs")
        elif op == "eigenvals":
            actual = prod((T - v) ** k for v, k in z)
            require(
                all(0 < k <= n for _, k in z) and sum(k for _, k in z) == n,
                "multiplicities do not sum to degree",
            )
        elif op == "eigenvects":
            require(
                all(0 < k <= n for _, k, _ in z) and sum(k for _, k, _ in z) == n,
                "multiplicities do not sum to degree",
            )
            actual = prod((T - v) ** k for v, k, _ in z)
            for v, k, vs in z:
                d = n - rank(a - v * S.eye(n))
                require(len(vs) == d and 0 < d <= k, "eigenspace dimension differs")
                b = S.Matrix.hstack(*vs)
                require(rank(b) == d, "eigenvectors dependent")
                pair(a * b, v * b)
        else:
            actual = prod(T - v**2 for v in z)
        left = S.Poly(S.expand(actual), T)
        right = S.Poly(S.expand(expected), T)
        roots = (
            [v for v, k, *_ in z for _ in range(k)]
            if op in ("eigenvals", "eigenvects")
            else None
        )
        for i in range(n + 1):
            # Condition the coefficient residual by the absolute elementary
            # symmetric sum, not by a coefficient potentially near zero.
            scale = (
                (
                    1
                    + sum(
                        prod(S.Abs(v) for v in group)
                        for group in combinations(roots, i)
                    )
                )
                if roots is not None
                else 1
            )
            eq.append((left.nth(n - i) / scale, right.nth(n - i) / scale))
    elif op == "LUdecomposition":
        l, u, swaps = z
        p = a.copy()
        for i, j in swaps:
            p.row_swap(i, j)
        pair(l * u, p)
        require(l.shape == (n, n) and u.shape == a.shape, "LU factor shapes")
        for i in range(n):
            pair(l[i, i], 1)
            for j in range(i + 1, n):
                pair(l[i, j], 0)
            for j in range(min(i, m)):
                pair(u[i, j], 0)
    elif op == "QRdecomposition":
        q, r = z
        require(q.cols <= min(a.shape), "too many orthonormal columns")
        require(q.cols == rank(a), "orthonormal column count differs from rank")
        pair(q * r, a)
        pair(q.H * q, S.eye(q.cols))
        for i in range(r.rows):
            for j in range(min(i, r.cols)):
                pair(r[i, j], 0)
    elif op == "cholesky":
        pair(z * z.H, a)
        for i in range(n):
            if z[i, i].is_nonpositive or z[i, i].is_real is False:
                raise AssertionError("Cholesky diagonal not positive real")
            for j in range(i + 1, n):
                pair(z[i, j], 0)
    elif op == "solve_linear_system":
        xs = S.symbols(f"u0:{m - 1}")
        r, p = reduce(a)
        if m - 1 in p:
            require(z is None, "inconsistent augmented rank")
        else:
            require(
                z is not None and set(z) == {xs[i] for i in p},
                "incorrect pivot variables or missing solutions",
            )
            for row, i in enumerate(p):
                pair(
                    z[xs[i]],
                    r[row, m - 1]
                    - sum(r[row, j] * xs[j] for j in range(m - 1) if j not in p),
                )
    elif op == "exp":
        # Exact diagonal or scalar plus nilpotent. Other shapes go to Arb.
        d = a[0, 0]
        b = a - d * S.eye(n)
        if all(a[i, j] == 0 for i in range(n) for j in range(n) if i != j):
            pair(z, S.diag(*(S.exp(a[i, i]) for i in range(n))))
        elif all(normalized(v) == 0 for v in b**n):
            f, p = S.eye(n), S.eye(n)
            for k in range(1, n):
                p = p * b / k
                f += p
            pair(z, S.exp(d) * f)
        else:
            return None
    else:
        raise Unknown(op)
    return eq


def match_real_spectrum(a, values):
    """Separated exact dyadic root isolators certify completeness and multiplicity."""
    p = S.Poly(S.expand(det(T * S.eye(a.rows) - a)), T)
    if not all(c.is_Rational for c in p.all_coeffs()):
        return None
    roots = p.intervals(eps=S.Rational(1, 2**80))
    if sum(k for _, k in roots) != a.rows or any(not v.is_Rational for v, _ in values):
        return None
    ordered = sorted(values)
    if [k for _, k in ordered] != [k for _, k in roots]:
        raise AssertionError("multiplicities differ from exact real root isolation")
    for j, ((v, k), ((lo, hi), _)) in enumerate(zip(ordered, roots, strict=True)):
        tol = (1 + max(abs(lo), abs(hi))) * S.Rational(1, 10**10)
        gaps = ([lo - roots[j - 1][0][1]] if j else []) + (
            [roots[j + 1][0][0] - hi] if j + 1 < len(roots) else []
        )
        if gaps:
            tol = min(tol, min(gaps) / 4)
        if v < lo - tol or v > hi + tol:
            raise AssertionError(
                f"eigenvalue {v} misses exact isolator ({lo}, {hi}) with tolerance {tol}"
            )
    return (
        "enclosed",
        f"{len(roots)} exact real isolators match distinct values and multiplicities",
    )


def check(op, a, z, approx=False):
    a, z = exactify(a), exactify(z)
    if op == "eigenvals" and approx and (matched := match_real_spectrum(a, z)):
        return matched
    if op in ("eigenvals", "eigenvects") and approx:
        # Approximate eigenvectors need residuals, not exact kernel ranks.
        eq = constraints("eigenvals", a, [(v, k) for v, k, *_ in z])
        if op == "eigenvects":
            for v, _, vs in z:
                for u in vs:
                    eq.extend(zip(a * u, v * u, strict=True))
    else:
        eq = constraints(op, a, z)
    if eq is not None and all(normalized(u - v) == 0 for u, v in eq):
        return "exact", f"{len(eq)} exact residuals and structural invariants"
    separated = 0
    with ctx.workprec(192):
        for p in samples(a):
            try:
                if eq is None:
                    b = acb_mat(a.rows, a.cols, [ball(v, p) for v in a]).exp()
                    pairs = [
                        (ball(z[i, j], p), b[i, j])
                        for i in range(a.rows)
                        for j in range(a.cols)
                    ]
                else:
                    pairs = [(ball(u, p), ball(v, p)) for u, v in eq]
            except Unknown:
                continue
            for u, v in pairs:
                # This is a documented approximate backward/residual screen,
                # never presented as an exact identity for float outputs.
                scale = 1 + abs(u) + abs(v)
                tol = scale * arb("1e-10") if approx else arb(0)
                if abs(u - v) > tol:
                    return (
                        "wrong",
                        f"certified residual at {p}: {u} vs {v} (limit {tol})",
                    )
            separated += 1
    return (
        "sampled" if separated else "unresolved"
    ), f"{separated} non-refuting Arb points; no exact identity claim"
