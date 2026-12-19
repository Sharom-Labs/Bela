"""Validate residuals and ranks, or compare to elementary membership predicates."""

import sympy as S
from cases import probes
from sympy.core.function import AppliedUndef


class Wrong(Exception):
    pass


class Decline(Exception):
    pass


def wire(value):
    return S.sympify(value, locals={"TupleArg": S.Tuple})


def require(ok, why):
    if not ok:
        raise Wrong(why)


def zero(expr):
    return S.simplify(S.combsimp(expr)) == 0


def recurrence(op, args, v):
    n = S.Symbol("n")
    a, b, c, d = args
    if op == "poly_inconsistent":
        require(
            v is None, "non-solution returned for inconsistent polynomial coefficients"
        )
        return "degree one forced; n and constant coefficients contradict"
    co, rhs, rank = {
        "init": ([a * b, -(a + b), 1], 0, 0),
        "poly": ([-1, 1], 2 * a * n + a + b, 1),
        "ratio": ([-(n + a), n + a + 2], 0, 1),
        "roots": ([a * b, -(a + b), 1], 0, 2),
        "repeated": ([a * a, -2 * a, 1], 0, 2),
        "factorial": ([-(n + a), 1], 0, 1),
        "forcing": ([-a, 1], (b - a) * b**n, 1),
    }[op]
    require(isinstance(v, S.Expr), "missing expression")
    constants = sorted(v.free_symbols - {n}, key=str)
    require(len(constants) == rank, "wrong number of free constants")
    require(
        zero(sum(k * v.subs(n, n + i) for i, k in enumerate(co)) - rhs),
        "nonzero recurrence residual",
    )
    require(
        all(zero(v.diff(k, l)) for k in constants for l in constants),
        "not an affine family",
    )
    if rank:
        m = S.Matrix([[v.diff(k).subs(n, i) for k in constants] for i in range(rank)])
        require(
            m.det().is_finite is True and m.det().is_zero is False,
            "missing independent initial states",
        )
    if op == "init":
        require(v.subs(n, 0) == c and v.subs(n, 1) == d, "wrong initial values")
    return f"exact residual, initial-state rank {rank}"


def pde(op, args, v):
    a, b, c, _ = args
    x, y = S.symbols("x y")
    if op.startswith("check"):
        require(isinstance(v, S.Tuple) and len(v) == 2, "missing verdict and residual")
        expected = (S.true, 0) if op == "check" else (S.false, b)
        require(
            v[0] == expected[0] and zero(v[1] - expected[1]),
            "incorrect residual or verdict",
        )
    else:
        u = S.Function("u")(x, y)
        require(isinstance(v, S.Equality) and v.lhs == u, "missing explicit solution")
        r = v.rhs
        weight = b * x + c * y if op == "separable" else b
        require(zero(r.diff(x) + a * r.diff(y) + weight * r), "nonzero PDE residual")
        fs = r.atoms(AppliedUndef)
        require(len(fs) == 1, "missing arbitrary characteristic profile")
        (f,) = fs
        require(
            len(f.args) == 1
            and zero(f.args[0].diff(x) + a * f.args[0].diff(y))
            and f.args[0].diff(y).is_zero is False,
            "not a characteristic coordinate",
        )
        multiplier = r.diff(f)
        require(
            zero(r - multiplier * f) and multiplier.is_zero is False,
            "not a full characteristic family",
        )
    return "exact differential residual and characteristic check"


def sets(case, op, args, v):
    a, b, c, d = args

    def interval(t, l, r, lo, ro):
        return (l < t or (l == t and not lo)) and (t < r or (t == r and not ro))

    if op == "measure":
        require(v == min(4, b) + 4, "incorrect length")
    elif op == "subset":
        require(
            v == (S.true if c % 2 else S.false), "incorrect endpoint subset verdict"
        )
    elif op == "finite":
        require(
            v
            == S.Tuple(
                *(
                    S.true if j in {k, a} - {b} else S.false
                    for k in (a, b, b + 1)
                    for j in (a, b, b + 1)
                )
            ),
            "incorrect specialized finite set",
        )
    else:
        pts = probes(case)
        require(
            isinstance(v, S.Tuple) and len(v) == len(pts),
            "missing membership observations",
        )
        for (r, i), actual in zip(pts, v, strict=True):
            t = S.Rational(r, 2)
            l = interval(t, a, a + 4, c % 2, d % 2)
            h = interval(t, a + b, a + b + 4, d % 2, c % 2)
            boundary = {a, a + b + 4}
            if b > 4 or (b == 4 and d % 2):
                boundary.update((a + 4, a + b))
            yes = bool(
                {
                    "union": l or h,
                    "intersection": l and h,
                    "complement": l and not h,
                    "xor": l != h,
                    "closure": a <= t <= a + 4 or a + b <= t <= a + b + 4,
                    "boundary": t in boundary,
                    "image_z": (t - a) % b == 0,
                    "image_r": True,
                    "condition": r % 2 == 0 and -a < t < a,
                    "range": t in range(a, a + 4 * b, b) if t.q == 1 else False,
                    "complex": l and 0 <= i <= 2 * b,
                    "solveset": l and t == a,
                    "solveset_linear": l and t < b,
                }[op]
                and (not i or op == "complex")
            )
            expected = S.true if yes else S.false
            if actual not in (S.true, S.false):
                raise Decline(f"indeterminate membership at {(r, i)}: {actual}")
            require(
                actual == expected,
                f"wrong membership at doubled coordinates {(r, i)}: {actual} vs {expected}",
            )
    return "exact point membership / endpoint logic"


def check(case, v):
    group, op = case.op.split(":")
    args = tuple(map(S.Integer, case.args))
    if group == "rec":
        return recurrence(op, args, v)
    if group == "pde":
        return pde(op, args, v)
    return sets(case, op, args, v)
