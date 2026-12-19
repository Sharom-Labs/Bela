"""Independent scalar certificates. A ball that overlaps is not an equality proof."""

from itertools import product

import sympy as s
from flint import acb, arb, ctx, fmpq


class Unsupported(ValueError):
    pass


def q(v):
    return arb(fmpq(int(v.p), int(v.q)))


def finite(v):
    if not v.is_finite():
        raise Unsupported("nonfinite enclosure or cut")
    return v


def ball(e, env):
    """Holomorphic enclosure, or refusal. Predicates must hold on the entire box."""
    if e in env:
        return env[e]
    if e.is_Rational:
        return acb(q(e))
    if e == s.I:
        return acb(0, 1)
    if e == s.pi:
        return acb(arb.pi())
    if e == s.E:
        return acb(1).exp()
    if e.is_Add:
        return finite(sum((ball(a, env) for a in e.args), acb(0)))
    if e.is_Mul:
        value = acb(1)
        for a in e.args:
            value *= ball(a, env)
        return finite(value)
    if e.is_Pow:
        a = ball(e.base, env)
        if e.exp.is_Integer and abs(e.exp) <= 128:
            if e.exp < 0 and a.contains(0):
                raise Unsupported("box contains pole")
            return finite(a ** int(e.exp))
        return finite((a.log(analytic=True) * ball(e.exp, env)).exp())
    if e.func == s.Piecewise:
        return ball(arm_on(e, env), env)
    if e.func == s.atan:
        a = ball(e.args[0], env)
        if not a.imag.is_zero():
            raise Unsupported("atan outside real enclosing interval")
        return acb(a.real.atan())
    if e.func in (s.sin, s.cos, s.tan, s.cot, s.exp, s.log, s.sinh, s.cosh):
        a = ball(e.args[0], env)
        if e.func == s.log:
            return finite(a.log(analytic=True))
        if e.func == s.cot:
            return finite(a.cos() / a.sin())
        return finite(getattr(a, e.func.__name__)())
    raise Unsupported(f"no analytic enclosure for {e.func}")


def arm_on(e, env):
    if e.func != s.Piecewise:
        return e
    for arm, guard in e.args:
        if guard == s.true:
            return arm
        if guard == s.false:
            continue
        if not guard.is_Relational:
            raise Unsupported("compound piecewise guard")
        # Only real guard variables; complex discs may still be used in
        # the selected arm when the test is independent of those variables.
        g = ball(guard.lhs - guard.rhs, env)
        if not (g.imag.is_zero() and (g.real > 0 or g.real < 0 or g.real.is_zero())):
            raise Unsupported("undecided piecewise guard on box")
        sign = 1 if g.real > 0 else -1 if g.real < 0 else 0
        if guard.func(s.Integer(sign), 0):
            return arm
    raise Unsupported("no piecewise arm")


def env_for(point):
    return {key: ball(s.sympify(value), {}) for key, value in point.items()}


def cauchy_difference(f, xs, point):
    """Central product stencil with multivariate Cauchy bound on truncation.

    The coefficient C_alpha on a polydisc of radius r is bounded by M/r^|alpha|.
    The stencil retains only odd exponents in each coordinate. Summing those
    geometric series, then removing alpha=(1,...,1), gives the error bound.
    """
    h = arb(fmpq(1, 2**26))
    for power in (3, 5, 7, 10):
        radius = arb(fmpq(1, 2**power))
        box = acb(arb(0, radius), arb(0, radius))
        try:
            majorant = ball(f, point | {x: point[x] + box for x in xs}).abs_upper()
        except Unsupported:
            continue
        break
    else:
        raise Unsupported("no certified analytic stencil neighborhood")
    total = acb(0)
    for signs in product((-1, 1), repeat=len(xs)):
        term = ball(
            f,
            point | {x: point[x] + sign * h for x, sign in zip(xs, signs, strict=True)},
        )
        total += (-1) ** signs.count(-1) * term
    k = len(xs)
    u = (h / radius) ** 2
    tail = ((1 - u) ** (-k) - 1) * majorant / radius**k
    return finite(
        total / (2 * h) ** k + acb(arb(0, tail.abs_upper()), arb(0, tail.abs_upper()))
    )


def derivative(f, x):
    """Formal derivative of the supported grammar on a differentiable branch."""
    if x not in f.free_symbols:
        return s.S.Zero
    if f == x:
        return s.S.One
    if f.is_Add:
        return s.Add(*(derivative(t, x) for t in f.args))
    if f.is_Mul:
        return s.Add(
            *(
                s.Mul(derivative(t, x), *f.args[:i], *f.args[i + 1 :])
                for i, t in enumerate(f.args)
            )
        )
    if f.is_Pow:
        a, b = f.args
        if x not in b.free_symbols:
            return b * a ** (b - 1) * derivative(a, x)
        return f * (derivative(b, x) * s.log(a) + b * derivative(a, x) / a)
    if f.func in (s.sin, s.cos, s.exp, s.log, s.sinh, s.cosh):
        (a,) = f.args
        factor = {
            s.sin: s.cos(a),
            s.cos: -s.sin(a),
            s.exp: s.exp(a),
            s.log: 1 / a,
            s.sinh: s.cosh(a),
            s.cosh: s.sinh(a),
        }[f.func]
        return factor * derivative(a, x)
    raise Unsupported("no exact derivative rule (possibly piecewise)")


def equal(f, g):
    if f == g:
        return True
    if f.has(s.zoo, s.oo, s.nan, -s.oo) or g.has(s.zoo, s.oo, s.nan, -s.oo):
        return False
    a, b = f.as_numer_denom()
    c, d = g.as_numer_denom()
    residual = a * d - b * c
    if residual == 0:
        return True
    # Trigonometric normal form: use one independent Laurent variable per phase.
    # Any identity in the larger free Laurent field implies the trig identity.
    trig = residual.atoms(s.sin, s.cos)
    phases = {v.args[0]: s.Dummy("phase") for v in trig}
    residual = residual.xreplace(
        {
            v: ((z - 1 / z) / (2 * s.I) if v.func == s.sin else (z + 1 / z) / 2)
            for v in trig
            for z in [phases[v.args[0]]]
        }
    )
    num, _ = residual.as_numer_denom()
    return (
        s.expand_mul(
            num.expand(
                multinomial=True,
                power_base=False,
                power_exp=False,
                log=False,
                basic=False,
            )
        )
        == 0
    )


def quadrature(f, x, lo, hi):
    def callback(z, _analytic):
        try:
            return ball(f, {x: z})
        except Unsupported:
            return acb(arb("nan"))

    return finite(
        acb.integral(
            callback,
            q(lo),
            q(hi),
            rel_tol=arb("1e-30"),
            abs_tol=arb("1e-30"),
            eval_limit=256,
            depth_limit=12,
        )
    )


def polynomial_integral(f, x, lo, hi):
    p = s.Poly(f, x, domain=s.QQ)
    return sum(
        coef * (hi ** (n + 1) - lo ** (n + 1)) / (n + 1) for (n,), coef in p.terms()
    )


ctx.prec = 144
