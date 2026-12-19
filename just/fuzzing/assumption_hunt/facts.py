"""Proof paths and certified point search for facts and refinement."""

from math import prod

import sympy as S
from flint import acb, arb, ctx
from region import REL, Partition, Unsupported, X, fraction, q
from wire import region


def sign(a):
    return 1 if a > 0 else -1 if a < 0 else 0 if a.is_zero() else None


def enclosure(e, v):
    if e == X:
        return v
    if e.is_Rational:
        return acb(q(e))
    if e == S.I:
        return acb(0, 1)
    if e == S.pi:
        return acb(arb.pi())
    if e.is_Add:
        out = sum((enclosure(i, v) for i in e.args), acb(0))
    elif e.is_Mul:
        out = prod((enclosure(i, v) for i in e.args), start=acb(1))
    elif e.is_Pow:
        a = enclosure(e.base, v)
        if e.exp.is_Integer:
            out = a ** int(e.exp)
        elif e.exp.is_Rational and a.imag.is_zero():
            if a.real.is_zero() and e.exp > 0:
                return acb(0)
            out = (abs(a.real).root(int(e.exp.q)) ** int(e.exp.p)) * (
                acb(1) if a.real > 0 else (acb(0, arb.pi() * q(e.exp))).exp()
            )
            if e.exp == S.S.Half and a.real < 0:
                out = acb(0, (-a.real).sqrt())
            if sign(a.real) is None:
                raise Unsupported("unseparated power cut")
        else:
            raise Unsupported("unsupported power enclosure")
    elif e.func is S.Piecewise:
        for f, g in e.args:
            if g is S.true:
                return enclosure(f, v)
            a = enclosure(g.lhs, v) - enclosure(g.rhs, v)
            if not a.imag.is_zero() or (s := sign(a.real)) is None:
                raise Unsupported("guard undecided")
            if REL[g.rel_op](s, 0):
                return enclosure(f, v)
        raise Unsupported("no arm")
    else:
        if len(e.args) != 1:
            raise Unsupported(f"no enclosure for {e}")
        a = enclosure(e.args[0], v)
        if e.func is S.Abs:
            out = acb(abs(a))
        elif e.func is S.sign and a.imag.is_zero() and (s := sign(a.real)) is not None:
            out = acb(s)
        elif e.func in (S.exp, S.sin, S.cos, S.log, S.tanh, S.coth, S.asin, S.acos):
            out = getattr(a, e.func.__name__)()
        else:
            raise Unsupported(f"no enclosure for {e}")
    if not out.is_finite():
        raise Unsupported("nonfinite enclosure")
    return out


def observed(name, v):
    real = True if v.imag.is_zero() else False if not v.imag.contains(0) else None
    s = sign(v.real)
    if name in ("real", "extended_real"):
        return real
    if name == "finite":
        return True
    if name == "zero":
        return (
            False
            if real is False or s in (-1, 1)
            else True
            if real and s == 0
            else None
        )
    if name in ("integer", "rational", "even"):
        if real is False:
            return False
        if real:
            if name == "integer" and v.real.floor() == v.real.ceil() - 1:
                return False
            if v.real.is_exact() and v.real.floor() == v.real:
                return name != "even" or int(v.real.unique_fmpz()) % 2 == 0
        return None
    name = name.removeprefix("extended_")
    rel = {
        "positive": ">",
        "negative": "<",
        "nonnegative": ">=",
        "nonpositive": "<=",
        "nonzero": "!=",
    }
    if name in rel:
        return (
            False
            if real is False
            else REL[rel[name]](s, 0)
            if real and s is not None
            else None
        )
    return None


def witnesses(domain):
    rs = list(map(S.Rational, (0, 1, -1, 2, -2, 3, -3, 8, -8))) + [
        S.Rational(n, d) for d in (2, 3, 5, 7) for n in (1, -1, 3, -3, 9, -9)
    ]
    if domain == "imaginary":
        return [(0, r) for r in rs if r]
    test = {
        "real": lambda r: True,
        "rational": lambda r: True,
        "integer": lambda r: r.q == 1,
        "zero": lambda r: r == 0,
        "nonzero": lambda r: r != 0,
        "positive": lambda r: r > 0,
        "negative": lambda r: r < 0,
        "nonnegative": lambda r: r >= 0,
    }[domain]
    return [(r, 0) for r in rs if test(r)]


def domain_test(p, domain):
    op = {
        "positive": ">",
        "negative": "<",
        "zero": "==",
        "nonnegative": ">=",
        "nonzero": "!=",
    }.get(domain)
    p.add(fraction(X)[0])
    if op:
        return p.region(("rel", op, X, S.S.Zero))
    if domain in ("real", "integer", "rational"):
        return lambda _: True  # sound superset for proof; never used to refute
    raise Unsupported("not a real-line domain")


def elementary_fact(e, fact, domain, answer):
    """Elementary proofs on the entire declared domain, not sample agreement."""
    order = {
        "positive": ">",
        "negative": "<",
        "nonnegative": ">=",
        "nonpositive": "<=",
        "nonzero": "!=",
        "zero": "==",
    }

    def classified(signs, *, real=True, integer=None, rational=None, finite=True):
        if fact in order:
            if not real:
                return False
            vals = {REL[order[fact]](s, 0) for s in signs}
            return next(iter(vals)) if len(vals) == 1 else None
        return {
            "real": real,
            "finite": finite,
            "integer": integer,
            "rational": rational,
        }.get(fact)

    ds = {
        "zero": {0},
        "positive": {1},
        "negative": {-1},
        "nonnegative": {0, 1},
        "nonzero": {-1, 1},
    }.get(domain, {-1, 0, 1})
    coeff, tail = e.as_coeff_Mul()
    if e.is_Mul and S.S.Zero in e.args and all(a in (S.S.Zero, X) for a in e.args):
        return classified({0}, integer=True, rational=True), "held zero times finite x"
    if e == S.Abs(X):
        return classified(
            {abs(t) for t in ds} if domain != "imaginary" else {1},
            integer=True if domain in ("integer", "zero") else None,
            rational=True if domain in ("integer", "rational", "zero") else None,
        ), "absolute value preserves rationality and maps real sign to magnitude"
    if e == S.tanh(X) and domain != "imaginary":
        return classified(
            ds
        ), "tanh on the real line is finite and has the sign of its argument"
    if domain == "imaginary":
        shifts = e.as_coeff_Add()
        if (
            tail == X
            or shifts[1] == X
            or (tail.is_Pow and tail.base == X and tail.exp.is_Integer)
        ):
            exponent = int(tail.exp) if tail.is_Pow else 1
            if exponent % 2:
                return (
                    classified(set(), real=False, integer=False, rational=False),
                    "nonzero imaginary component survives rational scaling/shift and odd powers",
                )
            s = (1 if coeff > 0 else -1) * (-1 if exponent % 4 == 2 else 1)
            return classified({s}), "even power on imaginary axis has a fixed real sign"
    if e.func is S.log and e.args[0] == X:
        if domain == "zero":
            return classified(
                set(), real=False, integer=False, rational=False, finite=False
            ), "zero is the logarithmic pole"
        if domain == "negative":
            return classified(
                set(), real=False, integer=False, rational=False
            ), "principal logarithm on negative axis has imaginary part pi"
        if domain == "positive" and fact == "real":
            return True, "principal logarithm on positive axis is real"
        if domain == "imaginary" and fact == "finite":
            return True, "principal logarithm is finite at nonzero imaginary values"
    if e == X**-1:
        if domain == "zero":
            return classified(
                set(), real=False, integer=False, rational=False, finite=False
            ), "zero is a pole of the reciprocal"
        if fact == "zero" and not answer:
            # Every finite nonzero point has a nonzero reciprocal, and
            # the pole maps to complex infinity rather than zero.
            return False, "reciprocal never vanishes at any finite input"
    offset, rest = e.as_coeff_Add()
    if rest == S.exp(X):
        if domain == "imaginary" and fact == "finite":
            return True, "exponential of finite imaginary x has unit modulus"
        if domain != "imaginary":
            if offset >= 0:
                return classified(
                    {1}
                ), "positive real exponential plus nonnegative constant"
            if domain == "zero":
                v = offset + 1
                return classified(
                    {(1 if v > 0 else -1) if v else 0}, integer=v.q == 1, rational=True
                ), "exp(0)=1"
            return classified(
                {-1, 0, 1}
            ), "real exponential plus real offset stays finite and real"
    if not e.free_symbols and fact in ("integer", "rational"):
        try:
            if S.Poly(S.minpoly(e, X), X).degree() > 1:
                return (
                    False,
                    "algebraic constant has minimal polynomial of degree greater than one",
                )
        except (NotImplementedError, ValueError):
            pass
    if domain == "zero" and e == X:
        return classified({0}, integer=True, rational=True), "domain fixes x=0"
    return None, ""


def exact_fact(e, fact, domain, answer):
    elementary, reason = elementary_fact(e, fact, domain, answer)
    if elementary is not None:
        return elementary, reason
    # Check by independent formulas; synthetic tags never grant a proof.
    if e.func in (S.asin, S.acos) and e.args[0].func is S.coth:
        (t,) = e.args[0].args
        if t.is_Rational and t and fact in ("real", "extended_real"):
            return False, "|coth(t)| > 1 for finite real t != 0"
    if (
        e.is_Add
        and fact in ("extended_positive", "extended_negative", "extended_real")
        and domain == "negative"
    ):
        inf = [t for t in e.args if t in (S.oo, -S.oo)]
        tail = [t for t in e.args if t not in inf]
        if len(inf) == len(tail) == 1:
            coeff, other = tail[0].as_coeff_Mul()
            if coeff and coeff.is_Rational and other == X**-S.S.Half:
                return (
                    False,
                    "x=-1 satisfies x<0; nonzero imaginary component survives extended-real addition",
                )
    if e.func is S.log and fact == "finite":
        (a,) = e.args
        coeff, tail = a.as_coeff_Mul()
        if coeff and coeff.is_Rational and tail == X:
            if domain in ("positive", "negative", "nonzero"):
                return True, "complex principal log finite on finite nonzero axis"
            if (
                domain in ("integer", "nonnegative", "real", "rational", "zero")
                and answer
            ):
                return False, "x=0 satisfies assumptions; log(0) is a pole"
            if domain == "zero":
                return False, "zero domain consists of the pole log(0)"
            if domain in ("integer", "nonnegative", "real", "rational") and not answer:
                return (
                    True,
                    "x=1 satisfies assumptions; log(nonzero rational) is finite",
                )
    if e.is_Rational and fact in ("rational", "integer", "even"):
        return {
            "rational": True,
            "integer": e.q == 1,
            "even": e.q == 1 and e.p % 2 == 0,
        }[fact], "exact rational normal form"
    if domain == "imaginary":
        if e == S.Abs(X) and fact in (
            "nonzero",
            "positive",
            "negative",
            "zero",
            "real",
            "finite",
        ):
            return fact not in ("negative", "zero"), "|i*t|=|t|>0 for real t != 0"
        if e.is_Pow and e.base == X and e.exp.is_Integer and e.exp % 2 == 0:
            k = int(e.exp) // 2
            if fact in ("nonzero", "positive", "negative", "zero", "real", "finite"):
                return {
                    "nonzero": True,
                    "positive": k % 2 == 0,
                    "negative": k % 2 == 1,
                    "zero": False,
                    "real": True,
                    "finite": True,
                }[fact], "(i*t)^(2k)=(-1)^k*t^(2k), t real nonzero"
        return None
    props = {
        "positive": ">",
        "negative": "<",
        "zero": "==",
        "nonzero": "!=",
        "nonnegative": ">=",
        "nonpositive": "<=",
    }
    if fact not in props and fact not in ("real", "finite", "rational", "integer"):
        return None
    p = Partition()
    admitted = domain_test(p, domain)
    _, d, h = fraction(e)
    p.add(d)
    p.add(h)
    test = p.region(("rel", props[fact], e, S.S.Zero)) if fact in props else None
    if not test and fact == "integer" and domain != "integer":
        return None
    if (
        not test
        and fact == "integer"
        and (
            d.degree()
            or h.degree()
            or not d
            or any(v.q != 1 for v in (fraction(e)[0].exquo(d)).all_coeffs())
        )
    ):
        return None
    if (
        not test
        and fact == "rational"
        and domain not in ("integer", "rational", "zero")
    ):
        return None
    actual = []
    for cell in p.cells():
        if not admitted(cell):
            continue
        if not p.sign(d, cell) or not p.sign(h, cell):
            return None
        actual.append(test(cell) if test else True)
    if actual and all(v == actual[0] for v in actual):
        return (
            actual[0],
            f"exact rational sign/domain partition ({len(actual)} admitted cells or covering superset)",
        )
    return None


def fact_check(e, fact, domain, answer):
    if answer is None:
        return "none", "predicate abstention"
    if type(answer) is not bool:
        return "unresolved", "not fuzzy bool"
    try:
        proof = exact_fact(e, fact, domain, answer)
    except Unsupported:
        proof = None
    with ctx.workprec(192):
        for a, b in witnesses(domain):
            try:
                v = enclosure(e, acb(q(S.Rational(a)), q(S.Rational(b))))
            except Unsupported:
                continue
            got = observed(fact, v)
            if got is not None and got != answer:
                return (
                    "wrong",
                    f"x={a}+({b})*I satisfies {domain}; {fact}={got} by Arb {v}",
                )
    if proof:
        got, detail = proof
        return ("exact" if got == answer else "wrong"), detail
    if not e.free_symbols:
        try:
            with ctx.workprec(192):
                v = enclosure(e, acb(0))
                if observed(fact, v) == answer:
                    return "exact", f"constant Arb proof: {v}"
        except Unsupported:
            pass
    return "unresolved", "no universal proof or separating witness"


def refine_check(e, got, domain):
    if e == got:
        return "exact", "unchanged expression"
    with ctx.workprec(192):
        for a, b in witnesses(domain):
            x = acb(q(S.Rational(a)), q(S.Rational(b)))
            try:
                want, have = enclosure(e, x), enclosure(got, x)
            except Unsupported:
                continue
            if not want.overlaps(have):
                return (
                    "wrong",
                    f"x={a}+({b})*I satisfies {domain}: Arb {want} excludes {have}",
                )
    if (
        domain != "imaginary"
        and e.is_Pow
        and e.base == S.Abs(X)
        and e.exp.is_Integer
        and e.exp % 2 == 0
        and got == X**e.exp
    ):
        return "exact", "|t|^(2k)=t^(2k) on the real line with shared poles"
    if (
        domain == "imaginary"
        and e.is_Pow
        and e.base == S.Abs(X)
        and e.exp.is_Integer
        and e.exp % 2 == 0
    ) and got == (-1) ** (e.exp // 2) * X**e.exp:
        return "exact", "x=i*t with real nonzero t: |i*t|^(2k)=(-1)^k*x^(2k)"
    # A finite decision tree selects rational branch expressions. Compile
    # all possible leaves before isolating, including pairwise differences.
    p = Partition()
    try:
        admitted = domain_test(p, domain)

        def compile(f):
            if f.func in (S.Abs, S.sign) and len(f.args) == 1:
                a = f.args[0]
            elif f.is_Pow and f.exp == S.S.Half and f.base.is_Pow and f.base.exp == 2:
                a = f.base.base
            else:
                a = None
            if a is not None:
                pos = p.region(("rel", ">", a, S.S.Zero))
                neg = p.region(("rel", "<", a, S.S.Zero))
                choices = (
                    [S.S.One, -S.S.One, S.Mul(0, a, evaluate=False)]
                    if f.func is S.sign
                    else [a, S.Mul(-1, a, evaluate=False), a]
                )
                return choices, lambda c: choices[0 if pos(c) else 1 if neg(c) else 2]
            if f.func is S.Piecewise:
                parts = [(compile(v), p.region(region(S, g, X))) for v, g in f.args]

                def pick(c):
                    for (_, pick_part), guard in parts:
                        status = guard(c)
                        if status is None:
                            raise Unsupported("undefined arm guard")
                        if status:
                            return pick_part(c)
                    raise Unsupported("no selected arm")

                return [v for (choices, _), _ in parts for v in choices], pick
            fraction(f)
            return [f], lambda _: f

        ls, left = compile(e)
        rs, right = compile(got)
        polys = {v: fraction(v) for v in ls + rs}
        for _, d, h in polys.values():
            p.add(d)
            p.add(h)
        residuals = {
            (l, r): p.add(polys[l][0] * polys[r][1] - polys[r][0] * polys[l][1])
            for l in ls
            for r in rs
        }
        count = 0
        for c in p.cells():
            if not admitted(c):
                continue
            l, r = left(c), right(c)
            ld, rd = (all(p.sign(v, c) for v in polys[t][1:]) for t in (l, r))
            if ld != rd or (ld and p.sign(residuals[l, r], c)):
                # Integer/rational domains were over-approximated, not grounds for refutation.
                return "unresolved", "branch proof failed on covering real partition"
            count += 1
        if count:
            return (
                "exact",
                f"{count} real branch cells with identical domains and rational values",
            )
    except Unsupported:
        pass
    return "unresolved", "no exact refinement identity or separating witness"
