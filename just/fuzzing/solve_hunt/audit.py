"""Mutate both soundness and completeness independently of either solver."""

from collections import Counter

import sympy as S
from hunt import Case, check, expected


def audit():
    stats = Counter()

    def run(c, good, name, bad, *, expected_count=None):
        fs, vs = c.input(S)
        n = expected(c, fs, vs) if expected_count is None else expected_count
        accept = check(c, good, n)
        if accept[0] != "checked":
            raise AssertionError((c, accept))
        stats[name, "attempted"] += 1
        reject = check(c, bad, n)
        if reject[0] not in ("wrong", "missing"):
            raise AssertionError((name, c, reject))
        stats[name, "rejected"] += 1

    def point(*xs, mult=None):
        return tuple(map(S.sympify, xs)), mult

    for i in range(1, 97):
        a, b = point(-i), point(i)
        roots = [a, b]
        c = Case("m", "solveset", f"x**2-{i * i}", real=True)
        run(c, roots, "drop-real-root", [a])
        run(c, roots, "duplicate-for-missing", [a, a])
        run(c, roots, "shift-root", [a, point(i + 1)])
        run(c, roots, "nonreal-in-real-domain", [a, point(S.I * i)])
        c = Case("m", "solveset", f"x**2+{i * i}")
        run(c, [point(S.I * i), point(-S.I * i)], "drop-complex-root", [point(S.I * i)])
        c = Case(
            "m",
            "solve",
            f"Mul((x-{i})*(x+{i}), Pow(x-{i},-1,evaluate=False), evaluate=False)",
        )
        run(c, [a], "insert-cancelled-pole", [a, b])
        c = Case("m", "roots", f"(x-{i})**3*(x+{i})")
        run(
            c,
            [point(-i, mult=1), point(i, mult=3)],
            "wrong-multiplicity",
            [point(-i, mult=1), point(i, mult=2)],
        )
        c = Case("m", "nonlinsolve", (f"y**2-{i * i}", "x-y**2"), "x y")
        p, q = point(i * i, -i), point(i * i, i)
        run(c, [p, q], "drop-system-root", [p])
        run(c, [p, q], "system-wrong-coordinate", [p, point(i * i + 1, i)])
        c = Case("m", "linsolve", (f"x+y-{i}", f"x-y-{i}"), "x y")
        run(c, [point(i, 0)], "linear-empty", [])
    for i in range(1, 33):
        # Projection onto x or y alone cannot separate all these points.
        # The mixed system is not in shape position and has complex fibres.
        c = Case("m", "nonlinsolve", (f"x**2+y**2-{i * i}", "x*y"), "x y")
        pts = [point(i, 0), point(-i, 0), point(0, i), point(0, -i)]
        run(c, pts, "drop-nonshape-root", pts[:-1])
        c = Case(
            "m",
            "nonlinsolve",
            (f"x**2+y**2+{i * i}", "x*y"),
            "x y",
            facts={"x": {"real": True}, "y": {"real": True}},
        )
        run(c, [], "complex-fibre-in-real-system", [point(S.I * i, 0)])
        c = Case(
            "m",
            "nonlinsolve",
            (
                f"x**2-{i * i}",
                "y-x",
                f"Mul(x**2-{i * i}, Pow(x-{i},-1,evaluate=False), evaluate=False)",
            ),
            "x y",
        )
        run(c, [point(-i, -i)], "saturated-system-pole", [point(-i, -i), point(i, i)])
    # Both mutations pass the original equation but violate Symbol facts.
    run(
        Case("m", "solve", "x**2-1", facts={"x": {"positive": True}}),
        [point(1)],
        "positive-assumption",
        [point(1), point(-1)],
        expected_count=1,
    )
    # A nonzero transcendental residual must have an Arb exclusion, not merely
    # contain a nonzero midpoint value. Stub the count, not the residual checker.
    run(
        Case("m", "solve", "sin(x)"),
        [point(0)],
        "ball-nonzero",
        [point(1)],
        expected_count=1,
    )
    return {
        k: (stats[k, "rejected"], stats[k, "attempted"])
        for k in sorted({k for k, _ in stats})
    }


if __name__ == "__main__":
    import json

    print(json.dumps(audit(), sort_keys=True))
