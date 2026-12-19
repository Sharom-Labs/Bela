"""Independent recurrences, exact comparison tests, and interval tails."""

from functools import cache
from math import prod

import sympy as S
from flint import arb, ctx, fmpq

PRODUCTS = {"prod", "proddo", "delta", "infprod", "infproddo"}


def bad(e):
    return e.has(S.zoo, S.nan, S.oo, -S.oo)


def reduce(e, n):
    # Shift identities on the integer lattice. At the initial point the
    # original answer is evaluated separately, before generic cancellation.
    def harmonic(h):
        x = h.args[0]
        p = h.args[1] if len(h.args) == 2 else 1
        d = S.expand(x - n)
        if not d.is_Integer or abs(d) > 24:
            return h
        return (
            S.harmonic(n, p) + sum((n + j) ** (-p) for j in range(1, int(d) + 1))
            if d >= 0
            else S.harmonic(n, p) - sum((n + j) ** (-p) for j in range(int(d) + 1, 1))
        )

    e = e.replace(lambda h: h.func is S.harmonic, harmonic)
    return S.cancel(S.expand_power_exp(S.combsimp(e)))


def direct(f, k, a, b, product):
    values = [f.subs(k, i) for i in range(a, b + 1)]
    if any(bad(x) for x in values):
        raise ValueError("undefined summand/factor")
    return prod(values, start=S.S.One) if product else sum(values, S.S.Zero)


def finite(c, f, k, a, b, z):
    product = c.op in PRODUCTS
    if b.is_Integer:
        want = direct(f, k, int(a), int(b), product)
        return (
            "exact" if S.expand(z - want) == 0 else "wrong",
            f"direct exact value {want}",
        )
    initial = z.subs(b, a - 1)
    identity = S.S.One if product else S.S.Zero
    for j in range(int(a) - 1, int(a) + 7):
        want = direct(f, k, int(a), j, product)
        got = z.subs(b, j)
        if bad(got) or (
            not got.has(S.Sum, S.Product, S.Piecewise)
            and S.expand(got - want).is_zero is False
        ):
            return "wrong", f"n={j} is allowed: {got} vs exact {want}"
    prev = z.subs(b, b - 1)
    residual = z - (prev * f.subs(k, b) if product else prev + f.subs(k, b))
    # Closed grammar: no conditional or unevaluated region, no unproved
    # denominators. Factory families only use positive bases at these bounds.
    if (
        z.has(S.Piecewise)
        or reduce(residual, b) != 0
        or S.expand(initial - identity) != 0
    ):
        return "unresolved", "recurrence or initial value not proved"
    den = S.fraction(S.together(z))[1]
    if den.has(b):
        try:
            pp = S.Poly(den, b)
            if pp.count_roots(a - 1, S.oo):
                return "unresolved", "potential denominator pole in claimed domain"
        except (S.PolynomialError, TypeError, ValueError):
            if not den.is_positive:
                return "unresolved", "denominator domain not proved"
    allowed = (
        S.harmonic,
        S.factorial,
        S.rf,
        S.ff,
        S.RisingFactorial,
        S.FallingFactorial,
    )
    for fun in z.atoms(S.Function):
        if fun.func not in allowed:
            return "unresolved", "function domain not certified"
        if fun.func in (S.harmonic, S.factorial):
            t = S.Poly(fun.args[0], b)
            if t.degree() > 1 or t.eval(a - 1) < 0 or t.LC() < 0:
                return "unresolved", "negative factorial/harmonic index possible"
        elif not (fun.args[0].is_Integer and fun.args[0] > 0):
            return "unresolved", "factorial base domain not certified"
    return (
        "exact",
        f"{'ratio (cross-multiplied)' if product else 'difference'} and F({a - 1})={identity}; integer n >= {a - 1}",
    )


def aq(x):
    x = S.Rational(x)
    return arb(fmpq(int(x.p), int(x.q)))


def value(e):
    if e.is_Rational:
        return aq(e)
    if e == S.pi:
        return arb.pi()
    if e == S.E:
        return arb(1).exp()
    if e.is_Add:
        return sum(map(value, e.args), arb(0))
    if e.is_Mul:
        return prod(map(value, e.args), start=arb(1))
    if e.is_Pow and e.exp.is_Integer:
        return value(e.base) ** int(e.exp)
    if (
        e.func is S.zeta
        and len(e.args) in (1, 2)
        and all(a.is_Rational for a in e.args)
    ):
        return value(e.args[0]).zeta(*map(value, e.args[1:]))
    if e.func in (S.log, S.exp):
        return getattr(value(e.args[0]), e.func.__name__)()
    raise ValueError(f"unsupported ball expression {e}")


def convergence(c):
    f, p, a = c.family, c.p, c.a
    if f == "pole" and c.c >= a:
        return False, "an included integer pole makes the series undefined"
    if f in ("oscillate", "bilateral"):
        return False, "terms fail the zero-term test on a subsequence/one ray"
    if f == "piecewise":
        return False, "odd harmonic subseries dominates half the harmonic series"
    if f == "harmonic" and p == 1:
        return False, "harmonic integral lower bound diverges"
    if f == "alternate" and p == 1:
        return c.op != "abs", "Leibniz alternating test, absolute harmonic divergence"
    if f == "productgeom":
        return False, "partial products tend to zero (not a nonzero product)"
    if f == "productzero" and a == 1:
        return False, "zero factor at k=1; all partial products vanish"
    if f == "ratio":
        return False, "product telescopes to a linearly unbounded value"
    if f in ("wallis", "producttail", "productzero"):
        return True, "positive factors with summable log deviations"
    return (
        True,
        "power majorant with exponent >1 or geometric ratio bounded away from 1",
    )


@cache
def enclosure(c):
    f, k, a, _b = c.problem(S)
    a = int(a)
    m = a + 127
    partial = direct(f, k, a, m, c.op in PRODUCTS)
    p, c0 = c.p, c.c
    fam = c.family
    if fam == "wallis":
        return (
            partial,
            partial * S.Rational(2 * m + 1, 2 * m),
            "Wallis integral inequalities",
        )
    if fam == "producttail":
        q = S.Rational(1, p)
        x = q ** (m + 1) / (1 - q)
        return partial, partial / (1 - x), "tail product <= exp(x) <= 1/(1-x)"
    if fam == "productzero":
        return (S.Rational(a - 1, a),) * 2 + (
            "exact telescoping factor ratio (valid also at zero)",
        )
    if fam == "rational":
        v = S.Rational(c0, (p - 1) * prod(range(a, a + p - 1)))
        return v, v, "exact antidifference 1/((p-1)*k*...*(k+p-2)); limit 0"
    if fam == "geometric":
        q = S.Rational(1, p)
        v = c0 * q**a / (1 - q)
        return v, v, "exact geometric remainder"
    if fam == "harmonic" and p > 1:
        return (
            partial + S.Rational(c0, (p - 1) * (m + 1) ** (p - 1)),
            partial + S.Rational(c0, (p - 1) * m ** (p - 1)),
            "integral sandwich",
        )
    if fam == "alternate":
        return *sorted(
            (partial, partial + f.subs(k, m + 1))
        ), "Leibniz first omitted term"
    if fam in ("hyper", "factorial"):
        return partial, partial + 2 * f.subs(k, m + 1), "successive ratios <= 1/2"
    raise ValueError("no tail enclosure")


def check(c, z):
    if c.op in ("conv", "abs", "pconv"):
        if z not in (True, False, S.true, S.false):
            return "none", "no convergence claim"
        want, proof = convergence(c)
        return ("exact" if bool(z) == want else "wrong"), proof
    if z is None or z.has(S.Sum, S.Product):
        return "declined", "unevaluated or unavailable"
    if c.family == "zero":
        return ("exact" if z == 0 else "wrong"), "every term is zero"
    f, k, a, b = c.problem(S)
    if b != S.oo:
        return finite(c, f, k, a, b, z)
    if c.family in ("oscillate", "bilateral") or (c.family == "harmonic" and c.p == 1):
        if z == S.oo and c.family in ("oscillate", "harmonic"):
            return "exact", "nonnegative divergent partial sums"
        return "wrong", "no finite limit: " + convergence(c)[1]
    if c.family == "productgeom":
        return (
            "exact" if z == 0 else "wrong"
        ), "q to unbounded triangular exponent tends to zero"
    lo, hi, proof = enclosure(c)
    if bad(z):
        return "wrong", "finite enclosure: " + proof
    if z == lo == hi:
        return "exact", proof
    with ctx.workprec(256):
        v = value(z)
        l, h = aq(lo), aq(hi)
        if not v.is_finite():
            raise ValueError("nonfinite candidate enclosure")
        if v < l or v > h:
            return "wrong", f"{v} outside [{l}, {h}]: {proof}"
    return "enclosed", proof
