"""Exact certificates using scalar arithmetic and minors, not an engine's matrix algorithms."""

from itertools import combinations, permutations
from math import gcd

import sympy as S


class Wrong(Exception):
    pass


class Decline(Exception):
    pass


def wire(value):
    if hasattr(value, "rows") and hasattr(value, "cols"):
        return {"matrix": [value.rows, value.cols, list(map(str, value))]}
    if isinstance(value, dict):
        return {"dict": [(str(k), wire(v)) for k, v in value.items()]}
    if isinstance(value, (tuple, list)):
        return [wire(x) for x in value]
    return str(value)


def read(value):
    if isinstance(value, list):
        return [read(x) for x in value]
    if isinstance(value, dict):
        if "dict" in value:
            return {S.sympify(k): read(v) for k, v in value["dict"]}
        r, c, data = value["matrix"]
        return S.Matrix(r, c, list(map(S.sympify, data)))
    return S.sympify(value)


def zero(a):
    if isinstance(a, S.MatrixBase):
        return all(map(zero, a))
    return S.cancel(S.expand(a)) == 0 or S.simplify(a) == 0


def must(p, msg):
    if not p:
        raise Wrong(msg)


def det(a):
    n = a.rows
    return S.expand(
        sum(
            (-1) ** sum(p[i] > p[j] for i in range(n) for j in range(i + 1, n))
            * S.prod(a[i, p[i]] for i in range(n))
            for p in permutations(range(n))
        )
    )


def minors(a, k):
    for rows in combinations(range(a.rows), k):
        for cols in combinations(range(a.cols), k):
            yield det(a.extract(rows, cols))


def rank(a):
    return next(
        (
            k
            for k in range(min(a.shape), 0, -1)
            if any(not zero(x) for x in minors(a, k))
        ),
        0,
    )


def columns(v, n):
    return S.Matrix.hstack(*v) if v else S.zeros(n, 0)


def monic_polynomial(a):
    t = S.Dummy("T")
    return t, det(t * S.eye(a.rows) - a)


def system(c):
    return (S.Matrix(c.entries), None if c.rhs is None else S.Matrix(c.rhs))


def expected_error(c, name):
    a, b = system(c)
    if c.family == "zero-pivot" and name == "ValueError":
        return zero(a[0, 0]) and any(not zero(a[i, 0]) for i in range(1, a.rows))
    if c.op == "gauss_jordan_solve" and name == "ValueError":
        return rank(a) < rank(a.row_join(b))
    if c.op == "diagonalize" and name == "MatrixError":
        t, p = monic_polynomial(a)
        es = S.roots(p, t)
        return sum(es.values()) == a.rows and any(
            a.rows - rank(a - lam * S.eye(a.rows)) < m for lam, m in es.items()
        )
    return False


def check(c, raw):
    a, b = system(c)
    n, m = a.shape
    v = read(raw)
    op = c.op
    if op == "det":
        must(zero(v - det(a)), "Leibniz determinant")
    elif op == "inv":
        must(
            v.shape == a.shape and zero(a * v - S.eye(n)) and zero(v * a - S.eye(n)),
            "two-sided inverse",
        )
    elif op == "adjugate":
        cof = S.Matrix(
            n, n, lambda i, j: (-1) ** (i + j) * det(a.minor_submatrix(j, i))
        )
        must(v.shape == cof.shape and zero(v - cof), "transposed cofactor matrix")
    elif op == "charpoly":
        t, p = monic_polynomial(a)
        must(
            len(v) == n + 1
            and zero(sum(vv * t ** (n - i) for i, vv in enumerate(v)) - p),
            "det(TI-A)",
        )
    elif op in ("eigenvals", "eigenvects"):
        t, p = monic_polynomial(a)
        ev = list(v.items()) if op == "eigenvals" else [(l, k) for l, k, _ in v]
        must(
            all(k.is_Integer and k > 0 for _, k in ev)
            and sum(k for _, k in ev) == n
            and all(not zero(l - ll) for i, (l, _) in enumerate(ev) for ll, _ in ev[:i])
            and zero(S.prod((t - l) ** k for l, k in ev) - p),
            "eigenvalue multiplicities versus det(TI-A)",
        )
        if op == "eigenvects":
            for l, _, bases in v:
                w = columns(bases, n)
                h = a - l * S.eye(n)
                must(
                    w.cols == n - rank(h) and rank(w) == w.cols and zero(h * w),
                    "complete independent eigenspace",
                )
    elif op in ("jordan_form", "diagonalize"):
        p, j = v
        must(
            p.shape == j.shape == a.shape and not zero(det(p)) and zero(a * p - p * j),
            "invertible similarity",
        )
        for i in range(n):
            for k in range(n):
                if i == k:
                    continue
                if op == "jordan_form" and k == i + 1:
                    must(
                        zero(j[i, k])
                        or (zero(j[i, k] - 1) and zero(j[i, i] - j[k, k])),
                        "Jordan links within blocks only",
                    )
                else:
                    must(zero(j[i, k]), "canonical sparsity")
    elif op in ("rref", "rank", "nullspace", "columnspace"):
        k = rank(a)
        if op == "rank":
            must(v == k, "rank by minors")
        elif op == "nullspace":
            w = columns(v, m)
            must(
                w.cols == m - k and rank(w) == w.cols and zero(a * w),
                "rank-nullity and independent kernel",
            )
        elif op == "columnspace":
            w = columns(v, n)
            must(
                w.cols == k and rank(w) == k and rank(a.row_join(w)) == k,
                "column space spans",
            )
        else:
            r, ps = v
            must(
                r.shape == a.shape and len(ps) == k and ps == sorted(set(ps)),
                "pivot count/order",
            )
            must(
                all(
                    list(r[:, j]) == list(S.eye(n)[:, i])
                    and all(zero(r[i, h]) for h in range(j))
                    for i, j in enumerate(ps)
                )
                and zero(r[k:, :])
                and rank(a.col_join(r)) == k,
                "reduced echelon in original row space",
            )
    elif op == "LUdecomposition":
        l, u, swaps = v
        pa = a.copy()
        for i, j in swaps:
            pa.row_swap(i, j)
        must(
            l.rows == n
            and zero(pa - l * u)
            and l.is_lower
            and u.is_upper
            and all(l[i, i] == 1 for i in range(l.cols)),
            "pivoted LU, unit L",
        )
    elif op in ("cholesky", "LDLdecomposition"):
        l, d = v if op == "LDLdecomposition" else (v, S.eye(n))
        must(
            l.shape == d.shape == a.shape
            and l.is_lower
            and d.is_diagonal()
            and zero(a - l * d * (l.T if c.variant.startswith("symmetric") else l.H)),
            "Hermitian triangular factorization",
        )
        if op == "LDLdecomposition":
            must(all(l[i, i] == 1 for i in range(n)), "unit LDL diagonal")
    elif op in ("solve", "gauss_jordan_solve"):
        sol = v if op == "solve" else v[0]
        must(
            sol.shape == (m, b.cols) and zero(a * sol - b),
            "solution satisfies all RHS columns",
        )
        if op == "gauss_jordan_solve":
            _, params, free = v
            k = m - rank(a)
            must(
                params.shape == (k, b.cols)
                and len(free) == k
                and len(set(params)) == k * b.cols
                and all(t.is_Symbol for t in params)
                and zero(sol[free, :] - params),
                "independent free coordinates",
            )
            base = sol.subs(dict.fromkeys(params, 0))
            derivs = [sol.diff(t) for t in params]
            must(
                zero(
                    sol
                    - base
                    - sum((t * w for t, w in zip(params, derivs)), S.zeros(*sol.shape))
                )
                and all(zero(a * w) for w in derivs),
                "affine full solution family",
            )
    elif op == "smith":
        sn, (d, l, r) = v
        must(
            sn.shape == d.shape == a.shape and l.shape == (n, n) and r.shape == (m, m),
            "Smith dimensions",
        )
        must(
            all(x.is_Integer for mat in (sn, d, l, r) for x in mat)
            and abs(det(l)) == abs(det(r)) == 1
            and zero(l * a * r - d),
            "integer unimodular Smith transforms",
        )
        ds = [abs(d[i, i]) for i in range(min(n, m))]
        must(
            d.is_diagonal()
            and sn.is_diagonal()
            and ds == [abs(sn[i, i]) for i in range(min(n, m))]
            and all(
                (ds[i] == ds[i + 1] == 0) or (ds[i] and ds[i + 1] % ds[i] == 0)
                for i in range(len(ds) - 1)
            ),
            "Smith normal divisibility and public consistency",
        )
    elif op == "hermite":
        h = v
        k = rank(a)
        must(
            h.shape == (n, k) and all(x.is_Integer for x in h), "integer HNF dimensions"
        )
        piv = [max((i for i in range(n) if h[i, j]), default=-1) for j in range(k)]
        must(
            piv == sorted(set(piv))
            and -1 not in piv
            and all(
                h[i, j] > 0 and all(0 <= h[i, l] < h[i, j] for l in range(j + 1, k))
                for j, i in enumerate(piv)
            ),
            "column Hermite form",
        )
        q = h[piv, :]
        # Back substitution on the triangular pivot-row matrix gives A=H*C.
        u = S.zeros(k, m)
        for i in reversed(range(k)):
            u[i, :] = (
                a[piv[i], :]
                - sum((q[i, j] * u[j, :] for j in range(i + 1, k)), S.zeros(1, m))
            ) / q[i, i]
        must(
            all(x.is_Integer for x in u) and zero(h * u - a),
            "all input columns belong to HNF lattice",
        )
        must(
            gcd(*(int(x) for x in minors(u, k))) == 1,
            "input generates HNF lattice (maximal-minor index one)",
        )
    else:
        raise Decline(op)
    return op
