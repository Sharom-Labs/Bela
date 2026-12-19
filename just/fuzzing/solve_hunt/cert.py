"""Small fail-closed certificate oracle, independent of the solver outputs."""

from collections import deque
from itertools import combinations

import sympy as S
from flint import acb, arb, fmpq, fmpz_poly
from sympy.polys.numberfields import to_number_field


class Unsupported(ValueError):
    pass


def ground(x):
    return not x.free_symbols and x.is_finite is True


def number(x):
    if not ground(x) or x.has(S.Float):
        raise Unsupported(f"not an exact finite constant: {x}")
    if x.is_Rational:
        return x
    return to_number_field(x)


def zero(x):
    if x == 0:
        return True
    if x.is_Rational:
        return False
    if x.has(S.Float) or x.is_finite is False:
        return None
    roots = x.atoms(S.CRootOf)
    if len(roots) == 1:
        (root,) = roots
        t = S.Dummy("t")
        try:
            n, d = S.cancel(x.xreplace({root: t})).as_numer_denom()
            p = S.Poly(root.poly.as_expr().xreplace({root.poly.gen: t}), t, domain=S.QQ)
            if not S.Poly(d, t, domain=S.QQ).rem(p).is_zero:
                return S.Poly(n, t, domain=S.QQ).rem(p).is_zero
        except S.PolynomialError:
            pass
    if x.free_symbols:
        # An identically zero polynomial after exact expansion is a proof.
        try:
            return (
                S.Poly(
                    x, *sorted(x.free_symbols, key=S.default_sort_key), domain=S.QQ
                ).is_zero
                or None
            )
        except S.polys.polyerrors.BasePolynomialError:
            return None
    # Sum of principal logs of positive real constants: no branch ambiguity.
    if x.is_Add and all(
        t.func == S.log and t.args[0].is_positive is True for t in x.args
    ):
        return zero(S.prod(t.args[0] for t in x.args) - 1)
    # A cheap exclusion before potentially expensive exact field construction.
    try:
        b = ball(x)
        if b.is_finite() and not b.contains(0):
            return False
    except Unsupported:
        pass
    if x.is_algebraic is True or x.has(S.CRootOf):
        try:
            return all(c == 0 for c in number(x).coeffs())
        except (
            ValueError,
            NotImplementedError,
            S.polys.polyerrors.BasePolynomialError,
        ):
            pass
    return None


def ball(x):
    """Rigorous acb evaluation on a closed, explicit grammar; no evalf inputs."""
    if x.is_Rational:
        return acb(arb(fmpq(int(x.p), int(x.q))))
    if x == S.I:
        return acb(0, 1)
    if x == S.pi:
        return acb(arb.pi())
    if x == S.E:
        return acb(1).exp()
    if x.is_Add:
        return sum(map(ball, x.args), acb(0))
    if x.is_Mul:
        a = acb(1)
        for t in x.args:
            a *= ball(t)
        return a
    if x.is_Pow and x.exp.is_Rational:
        a = ball(x.base)
        if x.exp.is_Integer:
            return a ** int(x.exp)
        # On the cut, support exact negative real bases, not uncertain balls
        # crossing the principal branch cut.
        if a.imag.is_zero() and a.real < 0:
            return ((-a).log() * ball(x.exp)).exp() * (
                ball(x.exp) * acb(0, arb.pi())
            ).exp()
        if a.real > 0 or not a.imag.contains(0):
            return a ** ball(x.exp)
    if x.func in (S.exp, S.sin, S.cos):
        return getattr(ball(x.args[0]), x.func.__name__)()
    if x.func == S.log:
        a = ball(x.args[0])
        if a.real > 0 or not a.imag.contains(0):
            return a.log()
    raise Unsupported(f"no enclosure rule for {x.func}")


def denom(f):
    """All source-tree inverse bases, before together/cancel can erase holes."""
    return {p.base for p in f.atoms(S.Pow) if p.exp.is_negative is True}


def exact_domain(x, constraints):
    predicates = {
        "real": "is_real",
        "positive": "is_positive",
        "negative": "is_negative",
        "nonzero": "is_nonzero",
        "integer": "is_integer",
        "nonnegative": "is_nonnegative",
    }
    return [
        getattr(x, predicates[k]) is v
        if getattr(x, predicates[k]) is not None
        else None
        for k, v in constraints.items()
    ]


def scalar_count(p, real):
    if p.is_zero:
        raise Unsupported("identically zero polynomial")
    if p.degree() == 0:
        return 0
    p = p.sqf_part()
    if real:
        # Poly.intervals isolates by exact continued fractions (Descartes).
        isolated = p.intervals()
        return len(isolated)
    _, q = p.clear_denoms(convert=True)
    roots = fmpz_poly([int(a) for a in reversed(q.all_coeffs())]).complex_roots()
    if (
        len(roots) != p.degree()
        or any(m != 1 or not a.is_finite() for a, m in roots)
        or any(a.overlaps(b) for (a, _), (b, _) in combinations(roots, 2))
    ):
        raise Unsupported("incomplete or overlapping complex isolation")
    return len(roots)


def count(fs, vs, real):
    """Lex Gröbner triangular fibres with rational or independent prefixes."""
    if len(vs) == 1:
        (x,) = vs
        p = S.Poly(0, x, domain=S.QQ)
        bad = S.Poly(1, x, domain=S.QQ)
        for f in fs:
            p = p.gcd(S.Poly(S.cancel(f).as_numer_denom()[0], x, domain=S.QQ))
            for base in denom(f):
                bad *= S.Poly(S.cancel(base).as_numer_denom()[0], x, domain=S.QQ)
        if p.is_zero or bad.is_zero:
            raise Unsupported("infinite or everywhere undefined input")
        q = p.sqf_part()
        return scalar_count(q.exquo(q.gcd(bad)), real)
    excluded = set().union(*(denom(f) for f in fs))
    if excluded:
        # Rabinowitsch trick: a unique auxiliary coordinate is present iff
        # every syntactically present denominator base is nonzero.
        w = S.Dummy("inv")
        bad = S.prod(S.cancel(b).as_numer_denom()[0] for b in excluded)
        fs = [S.cancel(f).as_numer_denom()[0] for f in fs] + [w * bad - 1]
        vs = (w, *vs)
    g = S.groebner(fs, *vs, order="lex", domain=S.QQ)
    if list(g) == [1]:
        return 0
    if not g.is_zero_dimensional:
        raise Unsupported("positive-dimensional polynomial system")
    t = vs[-1]
    (elim,) = [p for p in g.polys if not (p.as_expr().free_symbols - {t})]
    # Shape/graph case, including nonsquarefree eliminants. No projection
    # collisions: every other variable is determined, by a rational polynomial.
    equations = list(g)
    if len(equations) == len(vs) and all(
        any((e - v).free_symbols <= {t} for e in equations) for v in vs[:-1]
    ):
        return scalar_count(S.Poly(elim.as_expr(), t, domain=S.QQ), real)
    # Separated product of univariate factors.
    if len(equations) == len(vs) and {
        next(iter(e.free_symbols)) for e in equations if len(e.free_symbols) == 1
    } == set(vs):
        result = 1
        for e in equations:
            result *= scalar_count(S.Poly(e, *e.free_symbols, domain=S.QQ), real)
        return result
    return quotient_count(g, vs, real)


def quotient_count(g, vs, real):
    """Count through a separating rational projection, with nilpotents allowed.

    Over C the finite quotient is a product of local Artin algebras. Its trace
    form is the sum of evaluations weighted by the positive local dimensions;
    its rank is thus the number of geometric points. The eigenvalues of
    multiplication by a linear form are that form evaluated at the points.
    Equality of square-free charpoly degree and trace rank certifies separation.
    A real projected root then corresponds to a real point by conjugation.
    """
    lead = [p.monoms()[0] for p in g.polys]
    origin = (0,) * len(vs)
    todo = deque([origin])
    seen = {origin}
    basis = []
    while todo:
        m = todo.popleft()
        basis.append(m)
        for i in range(len(vs)):
            n = m[:i] + (m[i] + 1,) + m[i + 1 :]
            if n not in seen and not any(
                all(a >= b for a, b in zip(n, l, strict=True)) for l in lead
            ):
                todo.append(n)
                seen.add(n)
                if len(seen) > 32:
                    raise Unsupported("quotient dimension exceeds 32")

    def mul_matrix(m):
        cols = []
        for b in basis:
            term = S.prod(v ** (a + k) for v, a, k in zip(vs, m, b, strict=True))
            r = S.Poly(g.reduce(term)[1], *vs, domain=S.QQ)
            cols.append([r.coeff_monomial(c) for c in basis])
        return S.Matrix(cols).T

    multipliers = [mul_matrix(m) for m in basis]
    h = S.Matrix(
        len(basis),
        len(basis),
        lambda i, j: sum(
            multipliers[i][a, b] * multipliers[j][b, a]
            for a in range(len(basis))
            for b in range(len(basis))
        ),
    )
    rank = h.rank()
    coordinate = [
        mul_matrix(tuple(int(i == j) for j in range(len(vs)))) for i in range(len(vs))
    ]
    for k in range(1, 9):
        m = sum((k**i * M for i, M in enumerate(coordinate)), S.zeros(len(basis)))
        p = m.charpoly().as_poly(domain=S.QQ).sqf_part()
        if p.degree() == rank:
            return scalar_count(p, real)
    raise Unsupported("no certified separating projection in the bounded search")
