"""Checker mutation audit; verify each valid control before rejecting mutants."""

from collections import Counter

from run import OPS, Case, S, verify


def audit():
    tally = Counter()
    x = S.Symbol("x")
    for op in OPS:
        for i in range(250):
            a, b = i + 2, i % 19 + 1
            if op == "integrate":
                c = Case("audit", op, f"{a}*x**2+{b}*cos(x)", seed=i)
                good = S.Rational(a, 3) * x**3 + b * S.sin(x)
            elif op == "definite":
                c = Case("audit", op, f"{a}*x**2+{b}*x", seed=i)
                good = S.Rational(7 * a, 3) + S.Rational(3 * b, 2)
            elif op == "diff":
                c = Case("audit", op, f"{a}*x**3+{b}*sin(x)", seed=i)
                good = 3 * a * x * x + b * S.cos(x)
            else:
                c = Case(
                    "audit",
                    op,
                    f"(x**2-{a * a})/(x-{a})"
                    if op != "trigsimp"
                    else f"{a}*(sin({b}*x)**2+cos({b}*x)**2)",
                    seed=i,
                )
                good = x + a if op != "trigsimp" else S.Integer(a)
            if verify(c, good)[0] != "exact":
                raise RuntimeError(f"positive control failed: {c}")
            if op == "definite":
                mutants = {
                    "offset": good + 1,
                    "reversed": -good,
                    "endpoint": good * 2,
                    "missing": S.S.Zero,
                }
            else:
                mutants = {
                    "missing": S.S.Zero,
                    "reversed": -good,
                    "scale": 2 * good,
                    "spurious": good + x / S.Integer(11),
                }
            for kind, mutant in mutants.items():
                if verify(c, mutant)[0] != "wrong":
                    raise RuntimeError(
                        f"surviving {kind}: {c}, {mutant}: {verify(c, mutant)}"
                    )
                tally[op, kind] += 1
    return {op: {k: n for (o, k), n in tally.items() if o == op} for op in OPS}
