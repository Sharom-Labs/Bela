"""Exact rational-function certificates and independent principal-branch probes."""

from functools import reduce
from operator import mul

import sympy as S
from flint import acb, arb, ctx, fmpq, fmpq_mpoly_ctx


class Decline(ValueError):
    pass


class Undefined(Decline):
    """A proved undefined term (not merely an enclosure containing a pole)."""


def wire(m, e):
    """Read output trees without invoking a simplifier or evaluating constructors."""
    if e.is_Symbol:
        return S.Symbol(e.name)
    if e.is_Rational:
        return S.Rational(int(e.p), int(e.q))
    if e.is_Float:
        sign, man, exp, _ = map(int, e._mpf_)
        if abs(exp) > 1024:
            raise Decline("dyadic budget")
        return S.Rational((-man if sign else man) * 2 ** max(exp, 0), 2 ** max(-exp, 0))
    for name in ("I", "pi", "E", "oo", "zoo", "nan", "true", "false"):
        if e == getattr(m, name, None):
            return getattr(S, name)
    if e == -m.oo:
        return -S.oo
    name = e.func.__name__
    args = tuple(wire(m, a) for a in e.args)
    if name == "ExprCondPair":
        return S.functions.elementary.piecewise.ExprCondPair(*args)
    if name in {
        "Add",
        "Mul",
        "Pow",
        "log",
        "exp",
        "sin",
        "cos",
        "tan",
        "cot",
        "sinh",
        "cosh",
        "tanh",
        "coth",
        "Abs",
        "atan",
        "Piecewise",
        "Equality",
        "Unequality",
    }:
        return getattr(S, name)(*args, evaluate=False)
    raise Decline(f"unsupported result node {name}")


X, Y = S.symbols("x y")
POLYS = fmpq_mpoly_ctx.get(("x", "y"))


def ratio(e):
    """Cross products in Q[x,y]; no library simplifier used as the referee."""
    one = POLYS.constant(1)
    if e in (X, Y):
        return POLYS.gen(0 if e == X else 1), one
    if e.is_Rational:
        return POLYS.constant(fmpq(int(e.p), int(e.q))), one
    if e.is_Add or e.is_Mul:
        n, d = (POLYS.constant(0) if e.is_Add else one), one
        for arg in e.args:
            a, b = ratio(arg)
            n, d = (n * b + a * d if e.is_Add else n * a), d * b
        return n, d
    if e.is_Pow and e.exp.is_Integer and abs(e.exp) <= 24:
        n, d = ratio(e.base)
        k = int(e.exp)
        return (n**k, d**k) if k >= 0 else (d**-k, n**-k)
    raise Decline("outside exact rational grammar")


def principal_log(a):
    if a.is_zero():
        raise Undefined("logarithm of zero")
    if a.imag.is_zero() and a.real < 0:
        return acb((-a.real).log(), arb.pi())
    return finite(a.log(analytic=True))


def finite(a):
    if not a.is_finite():
        raise Decline("indeterminate Arb enclosure")
    return a


def ball(e, point):
    if e in point:
        return point[e]
    if e.is_Rational:
        return acb(arb(fmpq(int(e.p), int(e.q))))
    if e == S.I:
        return acb(0, 1)
    if e == S.pi:
        return acb(arb.pi())
    if e == S.E:
        return acb(1).exp()
    if e in (S.nan, S.zoo, S.oo, -S.oo):
        raise Undefined("nonfinite output")
    if e.is_Add:
        return finite(sum((ball(a, point) for a in e.args), acb(0)))
    if e.is_Mul:
        return finite(reduce(mul, (ball(a, point) for a in e.args), acb(1)))
    if e.is_Pow:
        a = ball(e.base, point)
        if e.exp.is_Integer and abs(e.exp) <= 128:
            if e.exp < 0 and a.is_zero():
                raise Undefined("reciprocal of exact zero")
            return finite(a ** int(e.exp))
        if e.exp == S.S.Half and a.imag.is_zero():
            if a.real >= 0:
                return acb(a.real.sqrt())
            if a.real < 0:
                return acb(0, (-a.real).sqrt())
        if a.is_zero() and e.exp.is_Rational and e.exp > 0:
            return acb(0)
        return finite((principal_log(a) * ball(e.exp, point)).exp())
    if e.func == S.Piecewise:
        for arm, guard in e.args:
            if guard == S.true:
                return ball(arm, point)
            if guard.func not in (S.Equality, S.Unequality):
                raise Decline("unsupported Piecewise guard")
            delta = ball(guard.lhs, point) - ball(guard.rhs, point)
            if delta.is_zero() == delta.contains(0):
                if delta.is_zero() == (guard.func == S.Equality):
                    return ball(arm, point)
            else:
                raise Decline("uncertain Piecewise guard")
        raise Undefined("no Piecewise arm")
    if e.func in (
        S.sin,
        S.cos,
        S.tan,
        S.cot,
        S.sinh,
        S.cosh,
        S.tanh,
        S.coth,
        S.exp,
        S.log,
        S.atan,
        S.Abs,
    ):
        a = ball(e.args[0], point)
        if e.func == S.log:
            return principal_log(a)
        if e.func == S.Abs:
            return acb(abs(a))
        if e.func == S.atan and not a.imag.is_zero():
            raise Decline("complex atan not certified")
        if e.func in (S.cot, S.coth):
            return finite(1 / (a.tan() if e.func == S.cot else a.tanh()))
        return finite(getattr(a, e.func.__name__)())
    raise Decline(f"unsupported Arb node {e.func}")


def address(raw):
    r, i, d = raw
    return acb(arb(fmpq(r, d)), arb(fmpq(i, d)))


def signed(e, point):
    """Tiny exact extended-real grammar for the signed-infinity recall cases."""
    if e == X:
        return S.Rational(point[0], point[2])
    if e.is_Rational or e in (S.oo, -S.oo, S.nan, S.zoo):
        return e
    if e.is_Add:
        return sum((signed(a, point) for a in e.args), S.S.Zero)
    if e.is_Mul:
        return reduce(mul, (signed(a, point) for a in e.args), S.S.One)
    raise Decline("not an extended-real control expression")


def check(c, source, answer):
    if c.family == "signed-infinity":
        for x, _ in c.probes():
            a, b = signed(source, x), signed(answer, x)
            if a != b:
                return {
                    "status": "wrong",
                    "point": [x],
                    "input_ball": str(a),
                    "output_ball": str(b),
                    "certificate": "extended-real",
                }
        return {"status": "exact", "certificate": "extended-real control"}
    exact = ""
    try:
        a, b = ratio(source)
        p, q = ratio(answer)
        if b and q and a * q == p * b:
            exact = "rational cross product"
    except Decline:
        pass
    if source == answer:
        exact = "identical expression tree"
    tested = skipped = 0
    for xx, yy in c.probes():
        for prec in (192, 384):
            with ctx.workprec(prec):
                point = {X: address(xx), Y: address(yy)}
                try:
                    a = ball(source, point)
                except Decline:
                    continue  # input must be in-domain and defined
                try:
                    b = ball(answer, point)
                except Undefined as err:
                    return {
                        "status": "wrong",
                        "point": [xx, yy],
                        "input_ball": a.str(18),
                        "output_ball": str(err),
                        "certificate": "new undefined point",
                    }
                except Decline:
                    continue
                if not a.overlaps(b):
                    return {
                        "status": "wrong",
                        "point": [xx, yy],
                        "input_ball": a.str(18),
                        "output_ball": b.str(18),
                        "certificate": f"disjoint Arb balls ({prec} bits)",
                    }
                if abs(a - b) < arb((1, -100)):
                    tested += 1
                    break
        else:
            skipped += 1
    return {
        "status": "exact" if exact else "sampled" if tested else "unresolved",
        "tested": tested,
        "skipped": skipped,
        "certificate": exact,
    }
