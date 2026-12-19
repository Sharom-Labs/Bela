# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0", "sympy_bela"]
# ///
"""Run from the synced worktree's Python environment."""

import argparse
import json
import random
import sys
from dataclasses import dataclass

import sympy as S
import sympy_bela.sympy as R
from cert import (
    T,
    Unsupported,
    full_tail,
    leading,
    limit_value,
    residual,
    sequence_limits,
)


@dataclass(frozen=True)
class Case:
    id: str
    f: str
    op: str = "limit"
    point: str = "0"
    side: str = "+"
    n: int = 4
    source: str = "seed"
    proof: str = ""
    positive_a: bool = False

    def input(self, m):
        x = m.Symbol("x")
        a = (
            m.Symbol("a", positive=True, finite=True)
            if self.positive_a
            else m.Symbol("a")
        )
        ns = dict(vars(m), x=x, a=a)
        return eval(self.f, ns), x, m.sympify(eval(self.point, ns))

    def run(self, m):
        f, x, z = self.input(m)
        if self.op == "limit":
            return m.limit(f, x, z, dir=self.side)
        if self.op == "aseries":
            return f.aseries(x, n=self.n)
        return getattr(f, self.op)(x, z, self.n, dir=self.side)


def coord(z, side):
    if z == S.oo:
        return 1 / T
    if z == -S.oo:
        return -1 / T
    return z + (T if side == "+" else -T)


def equal(a, b):
    return a == b or (
        a.is_finite is True and b.is_finite is True and S.expand(a - b).is_zero is True
    )


def local(f):
    """Normalize exact branch choices on a sufficiently small positive tail."""

    def sign(e):
        if e.is_positive is True:
            return 1
        if e.is_negative is True:
            return -1
        if e.is_zero is True:
            return 0
        _, b = leading(e, stop=8)
        if b is not None and b.is_real:
            if b.is_positive:
                return 1
            if b.is_negative:
                return -1
        raise Unsupported(f"undecided eventual sign: {e}")

    def pick(condition):
        if condition in (S.true, S.false):
            return bool(condition)
        if condition.is_Relational:
            v = sign(condition.lhs - condition.rhs)
            return bool(condition.func(S.Integer(v), 0))
        raise Unsupported(f"undecided eventual guard: {condition}")

    if f.func == S.Piecewise:
        for branch, cond in f.args:
            if pick(cond):
                return local(branch)
        raise Unsupported("no active piecewise branch")
    if f.func == S.log and f.args[0].is_extended_real:
        arg = f.args[0]
        if arg.subs(T, 0).is_negative:
            return S.log(-arg) + S.I * S.pi
    if f.is_Mul:
        coefficient, rest = f.as_independent(T, as_Add=False)
        if coefficient != 1 and rest.func == S.atan:
            return coefficient * local(rest)
    if f.func == S.atan and f.args[0].has(T):
        arg = f.args[0]
        k, b = leading(arg, stop=8)
        if k < 0 and b is not None and b.is_real and b.is_zero is False:
            return sign(arg) * S.pi / 2 - S.atan(S.cancel(1 / arg))
    return f


def unit_circle(f, x):
    if not f.is_Add or len(f.args) != 2:
        return False
    a, b = f.args
    if not all(u.is_Pow and u.exp == 2 for u in (a, b)):
        return False
    if {a.base.func, b.base.func} != {S.sin, S.cos} or a.base.args != b.base.args:
        return False
    return a.base.args[0].is_rational_function(x) and a.base.args[0].free_symbols <= {x}


def verify(c, value, exc=None):
    f, x, z = c.input(S)
    g = lambda side: local(f.xreplace({x: coord(z, side)}))
    if c.op == "limit":
        if c.proof in ("sin-pole", "sin-infinity"):
            lo, hi = sequence_limits(f, x, z)
            if exc or value.func.__name__ == "Limit":
                return (
                    "unresolved",
                    "nonexistence independently proved; solver not evaluated",
                )
            if value.func.__name__ == "AccumulationBounds" and tuple(value.args) == (
                lo,
                hi,
            ):
                return "checked", "two exact phase subsequences attain ±1; |sin|≤1"
            return "wrong", "two exact phase subsequences attain ±1"
        if c.proof == "opposite-absolute":
            # Along x=±1/k the ratio is identically ±1.
            return (
                ("checked", "x=±1/k gives ±1")
                if exc == "ValueError"
                else ("wrong", "x=±1/k gives ±1")
            )
        if c.proof == "unit-circle" and not unit_circle(f, x):
            raise Unsupported("not a certified unit-circle expression")
        manual = {
            "unit-circle": S.S.One,
            "flat-limit": S.S.Zero,
            "g8.1": -S.S.One,
            "g8.2": S.S.One,
            "g8.11": -S.exp(2),
            "g8.12": S.Integer(5),
            "g8.17": S.S.One,
            "g8.16": S.S.One,
        }
        sides = ("+", "-") if c.side == "+-" else (c.side,)
        expected = (
            [manual[c.proof]]
            if c.proof in manual
            else [limit_value(g(d)) for d in sides]
        )
        if len(expected) == 2 and not equal(*expected):
            a, b = expected
            if {a, b} == {S.oo, -S.oo} and value == S.zoo:
                return (
                    "checked",
                    "signed divergent sequences x=z±1/k; zoo denotes sphere limit, not a signed real limit",
                )
            return (
                ("checked", "x=z±1/k has different limits by the two Laurent proofs")
                if exc == "ValueError"
                else ("wrong", f"opposite germ limits {expected}")
            )
        want = expected[0]
        if exc or value.func.__name__ == "Limit":
            return "unresolved", f"not evaluated; certified limit is {want}"
        if not equal(want, value):
            return "wrong", f"certified limit {want}"
        if c.proof:
            return "checked", c.proof
        bounded = all(full_tail(g(d), value) for d in sides)
        return "checked", "exact Laurent/Taylor germ" + (
            " and shrinking Arb tail enclosures" if bounded else ""
        )
    if exc:
        return "unresolved", f"no expansion ({exc})"
    orders = value.atoms(S.Order)
    if len(orders) > 1:
        raise Unsupported("several remainder scales")
    requested = c.n
    if orders:
        (order,) = orders
        if order.variables != (x,) or order.point != (z,):
            return "wrong", "remainder declared at the wrong expansion point"
        k, coeff = leading(order.expr.xreplace({x: coord(z, c.side)}))
        if coeff is None:
            raise Unsupported("unknown declared remainder order")
        requested = max(c.n, k)
    # Remove O nodes even when a remainder is nested in a scale factor.
    body = value.replace(lambda a: isinstance(a, S.Order), lambda _: S.S.Zero)
    q = body.xreplace({x: coord(z, c.side)})
    if c.proof == "flat-series":
        # exp(-1/t^p) ≤ j! t^(pj) for each positive integer j.
        ok = residual(S.S.Zero, q, requested)
        return (
            "checked" if ok else "wrong"
        ), "all-orders exponential bound, then exact residual jet"
    if c.proof in ("g6.6", "g6.exp", "g6.sin"):
        # Replace the exact source with its same-scale analytic germ modulo t^n;
        # proofs (including the scale) are in docs/notes/limit-hunt-1.md.
        source = {
            "g6.6": S.cos(T),
            "g6.exp": S.exp(T),
            "g6.sin": S.exp(S.sin(T)) * S.cos(T),
        }[c.proof]
        if c.proof == "g6.6":
            q = S.expand(q * S.exp(1 / T))
            q = S.powsimp(q, combine="exp")
        if requested > c.n:
            raise Unsupported("declared order exceeds the scale comparison proof")
        ok = residual(source, q, requested)
        return (
            "checked" if ok else "wrong"
        ), f"{c.proof}: exact jet after bounded scale normalization"
    ok = residual(g(c.side), q, requested)
    return (
        "checked" if ok else "wrong"
    ), f"exact residual order {'>=' if ok else '<'} {c.n}"


def corpus(seed):
    r = random.Random(seed)
    for i in range(12):
        a, b, c = r.sample(range(1, 12), 3)
        d = r.choice(("+", "-"))
        yield Case(f"l{i}", f"{b}+{a}*sin(x-{c})", point=str(c), side=d)
        yield Case(f"p{i}", f"{a}/(x-{c})**{1 + i % 3}", point=str(c), side=d)
        yield Case(f"inf{i}", f"({a}*x+{b})/(x+{c})", point=r.choice(("oo", "-oo")))
        for op in ("series", "nseries"):
            yield Case(
                f"{op}{i}",
                r.choice(
                    (
                        f"exp({a}*x)/(1+{b}*x)",
                        f"log(1+{a}*x)*cos({b}*x)",
                        f"sqrt(1+{a}*x)/(1+{b}*x)",
                    )
                ),
                op,
                side=d,
                n=r.randrange(3, 7),
            )
        yield Case(f"as{i}", f"exp({a}/x)/(1+{b}/x)", "aseries", "oo", n=4)
    for i, (f, z, d) in enumerate(
        (
            ("x", "-oo", "+"),
            ("1/(x-1)", "1", "+"),
            ("1/(x-1)", "1", "-"),
            ("1/(5-x)**3", "5", "-"),
            ("1/sin(x)", "pi", "+"),
            ("1/cos(x)", "pi/2", "-"),
            ("sin(x)/x", "0", "+-"),
            ("1/x", "0", "+-"),
            ("(exp(x)-1)/x", "0", "+"),
        )
    ):
        yield Case(
            f"up-limit-{i}",
            f,
            point=z,
            side=d,
            source="test_limits.py:test_basic1/basic2",
        )
    for i, f in enumerate(
        ("x*log(2+x)", "1/(1-x)", "sqrt(1+x)", "exp(1/(1+x))", "exp(2+x)")
    ):
        yield Case(
            f"up-nseries-{i}", f, "nseries", n=5, source="test_nseries.py:test_nseries"
        )
    for i, f in enumerate(("exp(x)", "sin(x)", "cos(x)", "log(1+x)")):
        yield Case(
            f"up-series-{i}",
            f,
            "series",
            n=5,
            source="test_series.py:elementary inputs",
        )
    for d in ("+", "-", "+-"):
        yield Case(
            f"identity-{d}",
            "sin(1/x)**2+cos(1/x)**2",
            side=d,
            proof="unit-circle",
            source="focused",
        )
    yield Case(
        "identity-inf",
        "sin(x)**2+cos(x)**2",
        point="oo",
        proof="unit-circle",
        source="focused",
    )
    yield Case("osc-pole", "sin(1/x)", proof="sin-pole", source="focused")
    for z in ("oo", "-oo"):
        yield Case(
            f"osc-{z}", "sin(x)", point=z, proof="sin-infinity", source="focused"
        )
    yield Case(
        "opposite", "Abs(x)/x", side="+-", proof="opposite-absolute", source="focused"
    )
    for op in ("limit", "series", "nseries"):
        for d, f in (("+", "exp(-1/x)"), ("-", "exp(1/x)"), ("-", "exp(-1/x**2)")):
            yield Case(
                f"ess-{op}-{f}",
                f,
                op,
                side=d,
                proof="flat-limit" if op == "limit" else "flat-series",
                source="focused",
            )
    for op in ("limit", "series", "nseries"):
        yield Case(
            f"parameter-{op}", "exp(a*x)/(1+a*x)", op, positive_a=True, source="focused"
        )
    for idx, f in [
        ("8.1", "exp(x)*(exp(1/x-exp(-x))-exp(1/x))"),
        ("8.2", "exp(x)*(exp(1/x+exp(-x)+exp(-x**2))-exp(1/x-exp(-exp(x))))"),
        ("8.11", "(exp(x*exp(-x)/(exp(-x)+exp(-2*x**2/(x+1))))-exp(x))/x"),
        ("8.12", "(3**x+5**x)**(1/x)"),
        ("8.16", "(exp(4*x*exp(-x)/(1/exp(x)+1/exp(2*x**2/(x+1))))-exp(x))/exp(x)**4"),
        ("8.17", "exp(x*exp(-x)/(exp(-x)+exp(-2*x**2/(x+1))))/exp(x)"),
    ]:
        yield Case(
            f"g{idx}",
            f,
            point="oo",
            proof=f"g{idx}",
            source="Gruntz thesis pp.122–123 / test_gruntz.py",
        )
    for proof, f, n in [
        ("g6.6", "sin(1/x+exp(-x))-sin(1/x)", 6),
        ("g6.exp", "exp(x)*(exp(1/x+exp(-x))-exp(1/x))", 4),
        ("g6.sin", "exp(exp(x))*(exp(sin(1/x+exp(-exp(x))))-exp(sin(1/x)))", 4),
    ]:
        yield Case(
            proof,
            f,
            "aseries",
            "oo",
            n=n,
            proof=proof,
            source="Gruntz thesis pp.91–96 / test_aseries.py",
        )


def replay(c):
    rec = {
        "case": c.id,
        "op": c.op,
        "input": c.f,
        "point": c.point,
        "side": c.side,
        "order": c.n,
        "source": c.source,
    }
    for m in (R, S):
        exc = None
        raw = None
        try:
            raw = c.run(m)
        except Exception as e:  # noqa: BLE001 - report backend errors as data
            exc = type(e).__name__
        try:
            value = None if exc else (raw if m is S else S.sympify(m.srepr(raw)))
            verdict, evidence = verify(c, value, exc)
        except Exception as e:  # noqa: BLE001 - no proof is not a verdict
            verdict, evidence = "unresolved", f"{type(e).__name__}: {e}"
        rec[m.__name__.removesuffix(".sympy")] = {
            "value": str(raw) if not exc else exc,
            "verdict": verdict,
            "evidence": evidence,
        }
    return rec


def audit():
    results = {}

    def test(tag, c, control, mutation, *, error=None):
        if (
            verify(c, control, error)[0] != "checked"
            or verify(c, mutation)[0] != "wrong"
        ):
            raise AssertionError(
                (tag, c, verify(c, control, error), verify(c, mutation))
            )
        results[tag] = results.get(tag, 0) + 1

    x = S.Symbol("x")
    for k in range(1, 169):
        v = S.Integer(k)
        test("shift finite limit", Case("a", f"{k}+x"), v, v + 1)
        test("reverse side", Case("a", f"{k}/(x-1)", point="1", side="-"), -S.oo, S.oo)
        test("wrong infinity", Case("a", f"{k}*x", point="-oo"), -S.oo, S.oo)
        test(
            "lower coefficient",
            Case("a", f"exp({k}*x)", "series", n=3),
            1 + v * x + v * v * x * x / 2,
            1 + v * x,
        )
        test(
            "asymptotic coefficient",
            Case("a", f"{k}+1/x", "aseries", "oo", n=2),
            v + 1 / x,
            v - 1 / x,
        )
        test(
            "wrong branch jet",
            Case("a", f"{k}*Abs(x)", "nseries", side="-"),
            -v * x,
            v * x,
        )
    test(
        "false convergence",
        Case("a", "sin(1/x)", proof="sin-pole"),
        S.AccumBounds(-1, 1),
        S.S.Zero,
    )
    test(
        "false convergence",
        Case("a", "Abs(x)/x", side="+-", proof="opposite-absolute"),
        None,
        S.S.One,
        error="ValueError",
    )
    test(
        "flat term invented",
        Case("a", "exp(-1/x)", "series", proof="flat-series"),
        S.S.Zero,
        x,
    )
    test(
        "false remainder order",
        Case("a", "exp(x)", "series", n=2),
        1 + x + S.O(x**2),
        1 + x + S.O(x**3),
    )
    test(
        "wrong expansion point",
        Case("a", "exp(x)", "series", n=2),
        1 + x + S.O(x**2),
        1 + x + S.O((x - 1) ** 2, (x, 1)),
    )
    return results


if __name__ == "__main__":
    if S.__version__ != "1.14.0":
        raise RuntimeError(f"expected SymPy 1.14.0, got {S.__version__}")
    p = argparse.ArgumentParser()
    p.add_argument("--seed", type=int, default=877)
    p.add_argument("--only", default="")
    args = p.parse_args()
    print(json.dumps(audit(), sort_keys=True), file=sys.stderr)
    for c in corpus(args.seed):
        if args.only in c.id:
            print(json.dumps(replay(c)), flush=True)
