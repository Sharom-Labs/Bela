"""Independent Arb Taylor algebra, ray probes, and explicit leading scales."""

import itertools
from math import factorial

import sympy as S
from flint import acb, acb_series, arb, ctx, fmpq


class Decline(ValueError):
    pass


class Wrong(ValueError):
    pass


X = S.Symbol("x")
T = S.Symbol("t", positive=True)


def wire(m, raw):
    if isinstance(raw, list):
        return [wire(m, x) for x in raw]
    if raw is None:
        raise Decline("no claimed result")
    # srepr is local trusted output; keep held operators held where requested
    # by the producer. Order metadata is extracted separately before substitution.
    try:
        return S.sympify(m.srepr(raw), locals={"_eis": S.Function("_eis")})
    except (TypeError, S.SympifyError) as err:
        raise Decline(str(err)) from err


def scalar(e, env):
    if e in env:
        return env[e]
    if e.is_Rational:
        return acb(arb(fmpq(int(e.p), int(e.q))))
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
        v = 1
        for a in e.args:
            v = scalar(a, env) * v
        return v
    if e.is_Pow:
        a = scalar(e.base, env)
        if e.exp.is_Integer:
            return a ** int(e.exp)
        return a ** scalar(e.exp, env)
    if e.func == S.Abs:
        return acb(abs(scalar(e.args[0], env)))
    fn = e.func.__name__
    if fn in ("besselj", "polylog"):
        v = scalar(e.args[1], env)
        nu = scalar(e.args[0], env)
        return v.bessel_j(nu) if fn == "besselj" else v.polylog(nu)
    if fn == "_eis":
        a = scalar(e.args[0], env)
        return a.ei() * (-a).exp()
    if fn in (
        "exp",
        "log",
        "sin",
        "cos",
        "sinh",
        "cosh",
        "gamma",
        "erf",
        "erfc",
        "Ei",
        "li",
        "zeta",
    ):
        a = scalar(e.args[0], env)
        name = "ei" if fn == "Ei" else fn
        if isinstance(a, acb) and a.imag.is_zero() and fn in ("li", "Ei"):
            return acb(getattr(a.real, name)())
        return getattr(a, name)()
    raise Decline(f"unsupported node {fn}")


def monomial(e):
    """Extract one monomial in the positive local coordinate."""
    coeff, power = e.as_coeff_exponent(T)
    if coeff.has(T) or not power.is_Rational:
        raise Decline(f"not a monomial: {e}")
    return coeff, power


def coefficients(e):
    out = {}
    for entry in S.Add.make_args(S.expand(e, mul=True, multinomial=True, log=False)):
        a, n = monomial(entry)
        out[n] = out.get(n, S.S.Zero) + a
    return out


def close(a, b):
    if not a.is_finite() or not b.is_finite():
        raise Decline("nonfinite Arb coefficient")
    return a.overlaps(b) and abs(a - b) < arb((1, -90))


def jet_check(expected, got, orders):
    for k in set(orders) | set(got):
        a = expected[k] if k in orders else acb(0)
        b = scalar(got.get(k, S.S.Zero), {})
        if not a.overlaps(b):
            raise Wrong(
                f"coefficient t^{k}: required {a.str(18)}, returned {b.str(18)}"
            )
        if not close(a, b):
            raise Decline(f"wide coefficient at {k}")


def probes(f, q, n, scale="power"):
    """Certified point tests; finite samples alone do not prove a tail."""
    ratios = []
    for k in (4, 6, 8, 10):
        t = acb(arb((1, -k)))
        a, b = scalar(f, {T: t}), scalar(q, {T: t})
        multiplier = t**n if scale == "power" else t**n * (1 / t).exp()
        out = abs((a - b) / multiplier)
        if not out.is_finite():
            raise Decline("nonfinite ray enclosure")
        ratios.append(out)
    return [z.str(10) for z in ratios]


def local(c, f, value, x, at):
    direction = -1 if c.side == "-" else 1
    origin = (
        (1 if at == S.oo else -1) / T if at in (S.oo, -S.oo) else at + direction * T
    )
    a = f if c.op == "order" else f.xreplace({x: origin})
    if c.family == "directional":
        a = a.replace(lambda p: p.func == S.Abs and p.args[0] in (T, -T), lambda _: T)
        a = S.refine(a)
    if c.op == "lseries":
        # lseries counts nonzero terms, not degree; test the emitted prefix.
        if not value:
            raise Wrong("empty lazy series on a nonzero germ")
        terms = [v.xreplace({x: origin}) for v in value]
        exponents = []
        for v in terms:
            cs = coefficients(v)
            if len(cs) != 1:
                raise Decline("lazy series yielded more than one term")
            exponents.extend(cs)
        if any(a >= b for a, b in itertools.pairwise(exponents)):
            raise Wrong("lazy terms not in increasing order")
        value = sum(value, S.S.Zero)
        n = int(exponents[-1]) + 1
    else:
        n = c.n
    if c.op == "order":
        if not value.is_Order:
            raise Wrong("expected an Order class")
        exp = monomial(value.expr.xreplace({x: origin}))[1]
        if exp != n:
            raise Wrong(f"Order exponent {exp}; expected {n}")
        if tuple(value.variables) != (x,) or tuple(value.point) != (at,):
            raise Wrong("Order lost its point or variable")
        return {"method": "exact Order exponent arithmetic"}
    if c.op == "residue":
        series = scalar(
            S.cancel(T**c.shift * a), {T: acb_series([0, 1], prec=c.shift + 2)}
        )
        want = series[c.shift - 1]
        got = scalar(value, {})
        if not want.overlaps(got):
            raise Wrong(f"coefficient of (x-a)^-1: {want.str(18)}, got {got.str(18)}")
        if not close(want, got):
            raise Decline("wide residue")
        return {"method": "Taylor coefficient of cleared pole"}
    claimed = value.getO()
    if claimed is not None:
        exp = monomial(claimed.expr.xreplace({x: origin}))[1]
        if exp < n:
            raise Wrong(f"weaker Order t^{exp}, requested t^{n}")
        if tuple(claimed.variables) != (x,) or tuple(claimed.point) != (at,):
            raise Wrong("series Order point does not match request")
    q = value.removeO().xreplace({x: origin})
    if c.family == "li-pole":
        formal = acb_series([0, direction], prec=n + 2)
        log = (1 + formal).log()
        regular = direction / acb_series([log[k] for k in range(1, n + 2)], prec=n + 1)
        expected = {
            0: acb(arb.const_euler()),
            **{k: regular[k] / k for k in range(1, n)},
        }
        if direction < 0 and q.has(S.log(S.log(1 + direction * T))):
            # At t>0, li(1-t)=Ei(log(1-t)) is real. The principal log
            # of its inner negative real logarithm contributes +pi*i.
            z = acb(arb((1, -8)))
            av, bv = scalar(a, {T: z}), scalar(q, {T: z})
            if not av.imag.overlaps(bv.imag):
                raise Wrong(
                    f"real li below 1: Arb imaginary parts {av.imag}, {bv.imag}"
                )
        inner = S.log(1 + T)
        held = S.log(inner)
        if direction > 0 and q.has(held):
            tail = acb_series([log[k] for k in range(1, n + 2)], prec=n + 1).log()
            reg = scalar(
                q.xreplace({held: S.Symbol("H")}),
                {T: acb_series([0, 1], prec=n + 1), S.Symbol("H"): tail},
            )
            got = {k: reg[k] for k in range(n)}
            for k in range(n):
                if not close(got[k], expected[k]):
                    raise Wrong(
                        f"regular right li coefficient t^{k}: {got[k]} != {expected[k]}"
                    )
        else:
            q0 = S.expand(q - S.log(T), log=False)
            jet_check(expected, coefficients(q0), range(n))
        return {"method": "log-subtracted li derivative jet", "ratios": probes(a, q, n)}
    poly = scalar(
        S.cancel(a * T**c.shift) if c.shift else a,
        {T: acb_series([0, 1], prec=n + c.shift + 2)},
    )
    got = coefficients(q * T**c.shift)
    got = {k: v for k, v in got.items() if k < n + c.shift}
    jet_check(poly, got, range(n + c.shift))
    return {
        "method": "Arb Taylor jet (after clearing only known poles)",
        "ratios": probes(a, q, n),
    }


def special(c, f, value, x):
    q = value.xreplace({o: S.S.Zero for o in value.atoms(S.Order)}).xreplace({x: 1 / T})
    a = f.xreplace({x: 1 / T})
    family = c.family
    if family == "li-raw":
        # A polynomial in log(x) is little-o of x/log(x), whereas
        # li(x)/(x/log(x)) tends to 1 by l'Hôpital at positive infinity.
        L = S.Symbol("L")
        logpoly = q.xreplace({S.log(1 / T): L})
        if not logpoly.has(T) and logpoly.free_symbols <= {L}:
            raise Wrong("logarithmic powers miss li(x) ~ x/log(x)")
        raise Decline("non-polynomial logarithmic scale")
    if family == "li":
        a = T**-1 * S.exp(-1 / T) * S.Ei(1 / T)
    if family == "Ei-raw":
        norm = S.exp(-1 / T) / T
        a, q = a * norm, S.powsimp(q * norm, force=True)
        family = "Ei"
    if family in ("Ei", "li"):
        expected = {k: acb(factorial(k)) for k in range(c.n)}
    elif family == "erf":
        slope = f.args[0] / x
        if not slope.is_positive or not slope.is_Rational:
            raise Decline("erf scale is not a fixed positive multiple of x")
        # erfc(z) = 2/sqrt(pi) times the Gaussian tail integral. Repeated
        # integration by parts gives these alternating odd coefficients.
        z = slope / T
        normalized = S.powsimp(S.expand((1 - q) * S.exp(z * z)), force=True)
        expected = {}
        for k in range((c.n - 1) // 2 + 1):
            power = 2 * k + 1
            if power < c.n:
                v = (
                    (-1) ** k
                    * S.Rational(factorial(2 * k), 4**k * factorial(k))
                    / (S.sqrt(S.pi) * slope**power)
                )
                expected[power] = scalar(v, {})
        got = {k: v for k, v in coefficients(normalized).items() if k < c.n}
        jet_check({k: expected.get(k, acb(0)) for k in range(c.n)}, got, range(c.n))
        return {
            "method": "Gaussian-tail integration-by-parts coefficients",
            "ratios": probes(S.erfc(z) * S.exp(z * z), normalized, c.n),
        }
    elif family in ("zeta", "zeta-raw"):
        expected = {k: acb(int(k == 0)) for k in range(c.n)}
    elif family == "gamma":
        d = next(k for k in range(1, 5) if f.has(S.gamma(x + k)))
        exact = S.prod(1 + j * T for j in range(d))
        expected = {k: scalar(v, {}) for k, v in coefficients(exact).items() if k < c.n}
    elif family == "polylog":
        func = next(iter(f.atoms(S.polylog)), None)
        if func is not None:
            raise Decline("polylog input did not reduce to rational form")
        # Negative integer polylogarithms reduce to their rational generating
        # functions. The generator's base argument is a negative real ray.
        p = scalar(S.cancel(a), {T: acb_series([0, 1], prec=c.n + 2)})
        expected = {k: p[k] for k in range(c.n)}
    elif family in ("besselj", "besselj-raw"):
        exact = a
        if a.has(S.besselj):
            order = next(iter(a.atoms(S.besselj))).args[0]
            form = {
                S.Rational(1, 2): S.sin(1 / T),
                S.Rational(3, 2): T * S.sin(1 / T) - S.cos(1 / T),
                S.Rational(5, 2): (3 * T * T - 1) * S.sin(1 / T) - 3 * T * S.cos(1 / T),
            }[order]
            exact = form if family == "besselj" else S.sqrt(2 * T / S.pi) * form
        if S.expand(q - exact) == 0:
            return {
                "method": "exact half-integer Bessel recurrence",
                "ratios": probes(a, q, c.n),
            }
        raise Decline("oscillatory candidate not exactly normalized")
    else:
        raise Decline("non-polynomial comparison scale")
    if family not in ("erf", "zeta", "zeta-raw") and not a.has(T):
        raise Decline("unexpectedly constant oracle")
    got = {k: v for k, v in coefficients(q).items() if k < c.n}
    padded = {k: expected.get(k, acb(0)) for k in range(c.n)}
    jet_check(padded, got, range(c.n))
    return {
        "method": "known normalized asymptotic coefficients",
        "ratios": probes(a, q, c.n),
    }


def check(c, answer):
    ctx.cap = max(c.n + 8, 24)
    x, f, at, read = c.inputs(S)
    with ctx.workprec(256):
        if c.op in ("limit_seq", "limit"):
            a, b = (
                scalar(S.sympify(read(c.expected)), {}),
                scalar(answer, {}) if answer not in (S.oo, -S.oo) else None,
            )
            if c.family == "li-limit":
                vals = []
                for k in (8, 16, 32):
                    t = acb(k)
                    v = t * (t * (-t).exp() * t.ei() - 1)
                    vals.append(v.str(16))
            else:
                vals = [scalar(f, {x: acb(2**j)}).str(16) for j in (6, 10, 14, 18)]
            if b is None or not a.overlaps(b):
                raise Wrong(
                    f"limit {a.str(18)}, candidate {answer}; certified sequence {vals}"
                )
            if not close(a, b):
                raise Decline("wide limit comparison")
            return {
                "method": "exact limit by dominant terms or analytic germ",
                "sequence": vals,
            }
        if at in (S.oo, -S.oo) and c.family not in ("at-infinity", "order"):
            return special(c, f, answer, x)
        return local(c, f, answer, x, at)
