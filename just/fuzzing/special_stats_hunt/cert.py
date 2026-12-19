"""Arb interpreter for a small, explicit grammar and independent density integrals."""

from math import comb, factorial

import sympy as S
from cases import SPECIAL
from flint import acb, arb, ctx, fmpq


class Wrong(ValueError):
    pass


class Decline(ValueError):
    pass


def q(p, d=1):
    return acb(arb(fmpq(int(p), int(d))))


def wire(value):
    # This is trusted subprocess output, not text from the replay descriptor.
    return S.sympify(value, locals={"TupleArg": S.Tuple}, evaluate=False)


def polar(e, env):
    """Principal projection and certified winding of an explicit polar shift."""
    factors = S.Mul.make_args(e)
    angles = [f.args[0] for f in factors if f.func == S.exp_polar]
    base = scalar(S.Mul(*(f for f in factors if f.func != S.exp_polar)), env)
    if not angles:
        return base, 0
    theta = sum((scalar(t, env) for t in angles), acb(0))
    if not theta.real.is_zero():
        raise Decline("non-angular polar shift")
    projected = base * theta.exp()
    phase = base.arg() + theta.imag
    wind = (phase - projected.arg()) / (2 * arb.pi())
    for k in range(-4, 5):
        if abs(wind - k) < arb(1) / 4:
            return projected, k
    raise Decline("ambiguous polar winding")


def scalar(e, env):
    if e in env:
        return env[e]
    if e.is_Rational:
        return q(e.p, e.q)
    if e == S.I:
        return acb(0, 1)
    if e == S.pi:
        return acb(arb.pi())
    if e == S.E:
        return acb(1).exp()
    if e == S.EulerGamma:
        return acb(arb.const_euler())
    if e.is_Add:
        return sum((scalar(a, env) for a in e.args), acb(0))
    if e.is_Mul:
        v = acb(1)
        for a in e.args:
            v *= scalar(a, env)
        return v
    if e.is_Pow:
        a = scalar(e.base, env)
        return a ** (int(e.exp) if e.exp.is_Integer else scalar(e.exp, env))
    if e.func == S.Piecewise:
        for value, cond in e.args:
            if truth(cond, env):
                return scalar(value, env)
        raise Decline("no active Piecewise branch")
    name = e.func.__name__
    if name == "dirichlet_eta":
        s = scalar(e.args[0], env)
        return (1 - q(2) ** (1 - s)) * s.zeta()
    if name == "li":
        w = scalar(e.args[0], env).log()
        return acb(w.real.ei()) if w.imag.is_zero() else w.ei()
    if name == "hyper":
        a, b, z = e.args
        return scalar(z, env).hypgeom(
            [scalar(x, env) for x in a], [scalar(x, env) for x in b]
        )
    if name == "meijerg":
        a, b, z = e.args
        z = scalar(z, env)
        if not a[0] and not a[1] and len(b[0]) == 1 and not b[1]:
            return z ** scalar(b[0][0], env) * (-z).exp()
        if a == ((1, 1), ()) and b == ((1,), (0,)):
            return (1 + z).log()
        raise Decline("unsupported Meijer G signature")
    if not e.args:
        raise Decline(f"unsupported node {name}")
    if name in ("expint", "uppergamma", "besselj", "besseli") and e.args[1].has(
        S.exp_polar
    ):
        a = scalar(e.args[0], env)
        z, k = polar(e.args[1], env)
        phase = acb(0, 2 * arb.pi() * k)
        if name in ("besselj", "besseli"):
            v = z.bessel_j(a) if name == "besselj" else z.bessel_i(a)
            return v * (phase * a).exp()
        if name == "expint" and a == 1 or name == "uppergamma" and a.is_zero():
            return z.gamma_upper(0) - phase
        if not k:
            return (
                z.gamma_upper(a)
                if name == "uppergamma"
                else z ** (a - 1) * z.gamma_upper(1 - a)
            )
        raise Decline("unsupported polar gamma order")
    v = [scalar(a, env) for a in e.args]
    unary = {
        "Ei": "ei",
        "Si": "si",
        "Ci": "ci",
        "Shi": "shi",
        "Chi": "chi",
        "airyai": "airy_ai",
        "airybi": "airy_bi",
        "Abs": "abs",
        "arg": "arg",
        "re": "real",
        "im": "imag",
    }
    if name == "Ei" and v[0].imag.is_zero():
        return acb(v[0].real.ei())
    if name in ("Abs", "arg", "re", "im"):
        return acb(
            abs(v[0])
            if name == "Abs"
            else v[0].arg()
            if name == "arg"
            else v[0].real
            if name == "re"
            else v[0].imag
        )
    if name in unary or name in (
        "exp",
        "log",
        "sin",
        "cos",
        "sinh",
        "cosh",
        "gamma",
        "erf",
        "erfc",
        "elliptic_e",
        "elliptic_k",
    ):
        return getattr(v[0], unary.get(name, name))()
    if name in (
        "besselj",
        "besseli",
        "besselk",
        "bessely",
        "polylog",
        "legendre",
        "hermite",
    ):
        fn = {
            "besselj": "bessel_j",
            "besseli": "bessel_i",
            "besselk": "bessel_k",
            "bessely": "bessel_y",
            "polylog": "polylog",
            "legendre": "legendre_p",
            "hermite": "hermite_h",
        }[name]
        return getattr(v[1], fn)(v[0])
    if name == "polygamma":
        return v[1].polygamma(v[0])
    if name == "zeta":
        return v[0].zeta(*v[1:])
    if name == "beta":
        return v[0].gamma() * v[1].gamma() / (v[0] + v[1]).gamma()
    if name in ("uppergamma", "lowergamma", "expint"):
        return (
            v[1].gamma_upper(v[0])
            if name == "uppergamma"
            else v[1].gamma_lower(v[0])
            if name == "lowergamma"
            else v[1] ** (v[0] - 1) * v[1].gamma_upper(1 - v[0])
        )
    if name in ("factorial", "binomial") and all(a.is_Integer for a in e.args):
        return q((factorial if name == "factorial" else comb)(*map(int, e.args)))
    raise Decline(f"unsupported node {name}")


def truth(cond, env):
    if cond in (S.true, S.false):
        return cond == S.true
    if cond.func in (S.And, S.Or):
        return (all if cond.func == S.And else any)(truth(x, env) for x in cond.args)
    if cond.func == S.Not:
        return not truth(cond.args[0], env)
    if cond.is_Relational:
        d = scalar(cond.lhs, env) - scalar(cond.rhs, env)
        if d.imag.is_zero():
            d = d.real
            sign = 0 if d.is_zero() else 1 if d > 0 else -1 if d < 0 else None
            if sign is not None:
                return {
                    "==": sign == 0,
                    "!=": sign != 0,
                    "<": sign < 0,
                    "<=": sign <= 0,
                    ">": sign > 0,
                    ">=": sign >= 0,
                }[cond.rel_op]
        if cond.rel_op in ("==", "!=") and not d.contains(0):
            return cond.rel_op == "!="
    raise Decline(f"undecidable active condition {cond}")


def special(c, z):
    op = c.op
    a = q(c.args[2], 3)
    n, k = c.args[3:5]
    if op in ("hyper_power", "hyper_cancel"):
        return (1 - z) ** (-a if op == "hyper_power" else -1)
    if op == "hyper_log":
        return -(1 - z).log() / z
    if op == "hyper_boundary":
        return q(2)
    if op == "hyper_elliptic":
        return z.hypgeom([q(1, 2)] * 2, [q(1)])
    if op == "hyper_confluent":
        return (-z * z).hypgeom([q(1, 2)], [q(3, 2)])
    if op.startswith("meijer"):
        return (
            (1 + z).log()
            if op == "meijer_log"
            else (-z).exp() * (z**a if op == "meijer_simplify" else 1)
        )
    if op == "gamma_shift":
        return (z + 3).gamma()
    if op in ("beta_shift", "beta_gamma"):
        t = z + (op == "beta_shift")
        return t.gamma() * a.gamma() / (t + a).gamma()
    if op == "ei_li":
        return acb(z.real.ei()) if z.imag.is_zero() else z.ei()
    if op in ("erf_gamma", "ei_gamma", "si_expint", "ci_expint"):
        return getattr(
            z,
            {
                "erf_gamma": "erf",
                "ei_gamma": "ei",
                "si_expint": "si",
                "ci_expint": "ci",
            }[op],
        )()
    if op.startswith("bessel"):
        return getattr(
            z,
            {"bessel_ji": "bessel_j", "bessel_ij": "bessel_i", "bessel_ki": "bessel_k"}[
                op
            ],
        )(a)
    if op in ("airy_j", "airy_i"):
        return z.airy_ai() if op == "airy_j" else z.airy_bi()
    if op == "legendre_h":
        return z.legendre_p(5)
    if op == "hermite_h":
        return z.hermite_h(6)
    if op.startswith("elliptic_"):
        return z.elliptic_k() if op == "elliptic_h" else z.elliptic_e()
    if op == "gammasimp":
        return z.gamma() * (1 - z).gamma()
    if op == "combsimp":
        return q(comb(n, k), comb(n + 1, k))
    if op in ("poly_shift", "poly_zeta"):
        return (z + 3).polygamma(1) if op == "poly_shift" else z.polygamma(2)
    if op == "zeta_even":
        return q(2 * k).zeta()
    if op == "zeta_hurwitz":
        return q(3).zeta(q(1, 2))
    if op == "zeta_reflect":
        return z.zeta()
    if op == "polylog_minus":
        return q(-1).polylog(q(k))
    if op == "polylog_expand":
        return z.polylog(1)
    raise AssertionError(op)


def stats(c):
    d, op = c.op.split(":")
    n, p, i, k = c.args
    if d in ("die", "binomial"):
        items = [
            (
                j,
                q(1, n)
                if d == "die"
                else q(comb(n, j) * p**j * (8 - p) ** (n - j), 8**n),
            )
            for j in range(1 if d == "die" else 0, n + 1)
        ]
        cut = 1 if d == "die" else 0

        def integrate(f, lo, hi):
            return sum((w * f(q(j)) for j, w in items if lo < j <= hi), q(0))

        hi = n
        t = i
        density = next((w for j, w in items if j == i), q(0))
    else:
        lo = 0
        hi = n if d == "uniform" else 1
        cut = fmpq(1, 4)
        t = fmpq(i, 2 if d == "uniform" else 8)

        def pdf(x):
            return (
                q(1, n)
                if d == "uniform"
                else q(n * comb(n + p - 1, n)) * x ** (n - 1) * (1 - x) ** (p - 1)
            )

        def integrate(f, lo, hi):
            lo = max(lo, 0)
            hi = min(hi, n if d == "uniform" else 1)
            if hi <= lo:
                return q(0)
            return acb.integral(
                lambda x, analytic: pdf(x) * f(x),
                q(lo.numerator, lo.denominator),
                q(hi.numerator, hi.denominator),
            )

        density = pdf(q(t.numerator, t.denominator)) if lo <= t <= hi else q(0)
        if op == "transformed_density":
            density /= 2
    lo = -1 if d in ("die", "binomial") else 0
    if op in ("density", "transformed_density"):
        return density
    if op in ("P", "cdf"):
        return integrate(lambda x: q(1), lo, t)
    if op == "conditional":
        return integrate(lambda x: q(1), cut, t) / integrate(lambda x: q(1), cut, hi)
    if op == "given_E":
        return integrate(lambda x: x, cut, hi) / integrate(lambda x: q(1), cut, hi)
    if op == "E":
        return integrate(lambda x: x, lo, hi)
    if op == "moment":
        return integrate(lambda x: x**k, lo, hi)
    if op == "transformed":
        return integrate(lambda x: (2 * x - 1) ** 2, lo, hi)
    if op == "variance":
        return integrate(lambda x: x * x, lo, hi) - integrate(lambda x: x, lo, hi) ** 2
    raise AssertionError(op)


def check(c, value):
    with ctx.workprec(160):
        z = q(c.args[0], 8) + acb(0, 1) * q(c.args[1], 16384)
        expected = special(c, z) if c.op in SPECIAL else stats(c)
        observed = scalar(value, {S.Symbol("z"): z})
        if not observed.is_finite() or not expected.is_finite():
            raise Decline("nonfinite enclosure")
        if not observed.overlaps(expected):
            raise Wrong(f"disjoint Arb balls: {observed} != {expected}")
        if observed.rad() > q(1, 2**75).real or expected.rad() > q(1, 2**75).real:
            raise Decline("not a tight enclosure")
        return "Arb overlap at exact point"
