# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Inject a bad answer for each independently checked operation."""

import json
from collections import Counter

import sympy as S
from cert import check


def trials(i):
    a, b = S.Integer(i + 2), S.Integer(i + 3)
    d = S.diag(a, b)
    eye = S.eye(2)
    e1, e2 = eye[:, 0], eye[:, 1]
    u0, u1 = S.symbols("u0:2")
    yield "det", d, a * b, a * b + 1
    yield "inv", d, S.diag(1 / a, 1 / b), S.diag(1 / a, 2 / b)
    yield "rank", d, 2, 1
    yield "rref", d, (eye, (0, 1)), (eye, (1, 0)) if i % 2 else (d, (0, 1))
    yield "nullspace", S.diag(a, 0), [e2], [e1] if i % 2 else []
    yield "columnspace", S.diag(a, 0), [e1], [e2] if i % 2 else []
    yield "eigenvals", d, [(a, 1), (b, 1)], [(a, 2)] if i % 2 else [(a, 1), (b + 1, 1)]
    yield "eigenvects", d, [(a, 1, [e1]), (b, 1, [e2])], [(a, 1, [e2]), (b, 1, [e1])]
    yield "charpoly", d, [1, -a - b, a * b], [1, -a - b, a * b + 1]
    yield (
        "LUdecomposition",
        d,
        (eye, d, []),
        (eye, d, [(0, 1)]) if i % 2 else (eye, eye, []),
    )
    yield "QRdecomposition", d, (eye, d), (d, eye) if i % 2 else (eye, eye)
    yield "cholesky", d * d, d, -d if i % 2 else d + eye
    yield (
        "solve_linear_system",
        d.row_join(S.Matrix([a, b])),
        {u0: 1, u1: 1},
        {u0: 2, u1: 1} if i % 2 else None,
    )
    yield "singular_values", d, [b, a], [b + 1, a]
    x = S.Symbol("x", positive=True)
    a = S.Matrix([[x, a], [0, x]])
    good = S.exp(x) * S.Matrix([[1, a[0, 1]], [0, 1]])
    yield "exp", a, good, good + eye


def audit(n=1024):
    counts = Counter()
    for i in range(n):
        for name, a, good, mutant in trials(i):
            status, msg = check(name, a, good)
            if status not in ("exact", "enclosed"):
                raise RuntimeError((name, "control", status, msg))
            try:
                status, msg = check(name, a, mutant)
            except AssertionError:
                status = "wrong"
            if status != "wrong":
                raise RuntimeError((name, "mutant", status, msg))
            counts[name] += 1
        v = S.Float(i % 8 + 1) / 4
        a = S.diag(v, 2 * v)
        if (
            check("det", a, 2 * v * v, True)[0] != "exact"
            or check("det", a, 3 * v * v, True)[0] != "wrong"
        ):
            raise RuntimeError("dyadic ball separation control")
        counts["float-ball"] += 1
    return counts


if __name__ == "__main__":
    print(json.dumps(audit(), sort_keys=True))
