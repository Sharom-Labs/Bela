# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Exact stencil moments and rational-axis Rodrigues rotation certificates."""

import argparse
import importlib.util
import json
import math
import random
import sys
from collections import Counter
from fractions import Fraction as F
from pathlib import Path

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from just.fuzzing.hunt15_hunt.run import producer_backend

SEED = 160041
STENCILS = (
    "weights",
    "apply",
    "derivative",
    "differentiate",
    "mixed",
    "symbolic_weights",
)
ROTATIONS = ("from_matrix", "to_matrix", "about_point", "rotate_point", "axis_angle")


def generate():
    rng = random.Random(SEED)
    for i in range(24):
        n = rng.randrange(2, 6)
        xs = rng.sample(range(-9, 10), n)
        c = rng.randint(-5, 5)
        den = rng.randint(1, 4)
        order = rng.randrange(n)
        degree = rng.randrange(n)
        for model in STENCILS:
            yield {
                "family": "stencils",
                "model": model,
                "i": i,
                "xs": xs,
                "center": c,
                "den": den,
                "order": order,
                "degree": degree,
                "ys": rng.sample(range(-30, 31), n),
            }
    axes = [(1, 0, 0), (0, 1, 0), (0, 0, -1), (1, 2, 0), (0, 1, -2), (1, -2, 3)]
    axes += [
        tuple(rng.sample((-6, -5, -4, -3, -2, 1, 2, 3, 4, 5, 6), 3)) for _ in range(18)
    ]
    for i, axis in enumerate(axes):
        p = rng.sample(range(-9, 10), 3)
        v = rng.sample(range(-9, 10), 3)
        for a in (0, rng.choice([-3, -2, -1, 1, 2, 3])):
            for model in ROTATIONS:
                yield {
                    "family": "rotations",
                    "model": model,
                    "i": i,
                    "axis": axis,
                    "a": a,
                    "p": p,
                    "v": v,
                }


def rat(m, f):
    return m.Rational(f.numerator, f.denominator)


def is_rational(value):
    return isinstance(value, int) or getattr(value, "is_Rational", False)


def as_fraction(value):
    if isinstance(value, int):
        return F(value)
    return F(int(value.p), int(value.q))


def signed_square(value):
    """Exact sign and square for real rational multiples of square roots."""
    if is_rational(value):
        q = as_fraction(value)
        return (q > 0) - (q < 0), q * q
    if getattr(value, "is_Mul", False):
        sign, square = 1, F(1)
        for arg in value.args:
            part = signed_square(arg)
            if part is None:
                return None
            sign *= part[0]
            square *= part[1]
        return sign, square
    if getattr(value, "is_Pow", False):
        base, exponent = value.args
        if base.is_Rational and exponent.is_Rational:
            b, e = as_fraction(base), as_fraction(exponent)
            if b > 0 and e in (F(1, 2), F(-1, 2)):
                return 1, b ** int(2 * e)
    return None


def check_axis(got, expected):
    """Certify unit components and a common global sign, not each sign separately."""
    length_squared = sum(x * x for x in expected)
    signs = set()
    for component, x in zip(got, expected, strict=True):
        part = signed_square(component)
        if part is None:
            return (
                "wrong" if str(component) in {"nan", "zoo", "oo", "-oo"} else "declined"
            )
        sign, square = part
        if square != F(x * x, length_squared):
            return "wrong"
        if x:
            signs.add(sign if x > 0 else -sign)
    return "pass" if len(signs) == 1 else "wrong"


def exact(got, wanted):
    """Compare a rational output, without numerical approximation."""
    if is_rational(got):
        return "pass" if as_fraction(got) == wanted else "wrong"
    # Non-rational output without a proof is not a certified failure.
    return "wrong" if str(got) in {"nan", "zoo", "oo", "-oo"} else "declined"


def combine(statuses):
    return max(
        statuses, key=("pass", "declined", "wrong", "error").index, default="pass"
    )


def lagrange(xs, ys, center, order):
    """Coefficient in the shifted Lagrange interpolant, times order factorial."""
    total = F(0)
    for i, x in enumerate(xs):
        poly, denom = [F(1)], F(1)
        for j, other in enumerate(xs):
            if i == j:
                continue
            poly = [
                p * (center - other) + prev
                for p, prev in zip(poly + [0], [0] + poly, strict=True)
            ]
            denom *= x - other
        if order < len(poly):
            total += ys[i] * poly[order] / denom
    return math.factorial(order) * total


def stencils(m, case):
    model, o, k = (case[key] for key in ("model", "order", "degree"))
    xs = [F(x, case["den"]) for x in case["xs"]]
    c = F(case["center"], case["den"])
    xx = [rat(m, x) for x in xs]
    cc = rat(m, c)
    x, y, h = m.symbols("x y h")
    if model in {"weights", "symbolic_weights"}:
        # Test orders above a prefix's polynomial degree (the required zero rows).
        if model == "symbolic_weights":
            xs, xx = xs[:3], [cc + h * t for t in xx[:3]]
            o = min(o, 3)
        result = m.finite_diff_weights(o, xx, cc)
        n = len(xs)
        if len(result) != o + 1 or any(len(rows) != n for rows in result):
            return result, "wrong"
        checks = []
        for h0 in (-2, 3) if model == "symbolic_weights" else (None,):
            offsets = [t * h0 if h0 is not None else t - c for t in xs]
            for order, rows in enumerate(result):
                for j, row in enumerate(rows):
                    if len(row) != n:
                        return result, "wrong"
                    w = [
                        t.subs(h, h0)
                        if h0 is not None and not isinstance(t, int)
                        else t
                        for t in row
                    ]
                    checks.extend(exact(t, F(0)) for t in w[j + 1 :])
                    if not all(map(is_rational, w[: j + 1])):
                        checks.extend(
                            exact(t, F(0))
                            if str(t) in {"nan", "zoo", "oo", "-oo"}
                            else "declined"
                            for t in w[: j + 1]
                        )
                        continue
                    weights = list(map(as_fraction, w[: j + 1]))
                    checks.extend(
                        "pass"
                        if sum(w * u**d for w, u in zip(weights, offsets))
                        == (math.factorial(d) if order == d else 0)
                        else "wrong"
                        for d in range(j + 1)
                    )
        return result, combine(checks)
    if model == "apply":
        # Include underdetermined derivative orders: the derivative of the interpolant is zero.
        o = len(xs) if case["i"] % 4 == 0 else o
        ys = case["ys"]
        result = m.apply_finite_diff(o, xx, list(map(m.Integer, ys)), cc)
        return result, exact(result, lagrange(xs, ys, c, o))
    o = max(1, o)
    f = (x - cc) ** k + 3 * (x - cc) ** o
    wanted = F(math.factorial(o) * (3 + (k == o)))
    if model == "derivative":
        result = m.Derivative(f, (x, o)).as_finite_difference(points=xx, x0=cc)
    elif model == "differentiate":
        result = m.differentiate_finite(f, (x, o), points=xx, x0=cc)
    else:
        # The first variable's stencil must leave the y derivative intact.
        result = m.Derivative(f * y**2, (x, o), y).as_finite_difference(
            points=xx, x0=cc, wrt=x
        )
        evaluated = result.doit()
        return result, combine(
            exact(evaluated.subs(y, t), 2 * t * wanted) for t in (-1, 0, 2)
        )
    return result, exact(result, wanted)


def rodrigues(a, u, p):
    # cos(theta) = (a^2 - u.u)/(a^2 + u.u); sin(theta)*axis = 2*a*u/(a^2 + u.u).
    # Compute by projecting onto the axis and rotating the perpendicular plane.
    s = sum(x * x for x in u)
    parallel = [F(sum(x * y for x, y in zip(u, p, strict=True)) * x, s) for x in u]
    cross = [
        u[(i + 1) % 3] * p[(i + 2) % 3] - u[(i + 2) % 3] * p[(i + 1) % 3]
        for i in range(3)
    ]
    return [
        q + (r - q) * F(a * a - s, a * a + s) + F(2 * a * t, a * a + s)
        for q, r, t in zip(parallel, p, cross, strict=True)
    ]


def rotations(m, case):
    model, a, u, p, v = (case[key] for key in ("model", "a", "axis", "p", "v"))
    basis = [(1, 0, 0), (0, 1, 0), (0, 0, 1)]
    rows = list(zip(*(rodrigues(a, u, e) for e in basis), strict=True))
    q = m.Quaternion(a, *u)
    if model == "from_matrix":
        result = m.Quaternion.from_rotation_matrix(
            m.Matrix([[rat(m, x) for x in row] for row in rows])
        )
        # Both signs represent the same rotation; check unit axes independently.
        got = [result.a, result.b, result.c, result.d]
        return result, check_axis(got, (a, *u))
    if model in {"to_matrix", "about_point"}:
        centered = model == "about_point"
        result = q.to_rotation_matrix(
            v if centered else None, homogeneous=bool(case["i"] % 2)
        )
        if centered:
            offset = [x - y for x, y in zip(v, rodrigues(a, u, v), strict=True)]
            rows = [(*row, t) for row, t in zip(rows, offset, strict=True)] + [
                (0, 0, 0, 1)
            ]
        if result.shape != (len(rows), len(rows)):
            return result, "wrong"
        return result, combine(
            exact(x, y)
            for x, y in zip(result, sum((tuple(r) for r in rows), ()), strict=True)
        )
    if model == "axis_angle":
        # Independent quarter-turn/half-turn witnesses, exercising scaled axes.
        angle = m.pi if a == 0 else m.pi / 2
        direction = [0, 0, 0]
        direction[case["i"] % 3] = 1 if case["i"] % 2 else -1
        scale = 1 + sum(abs(x) for x in u)
        result = m.Quaternion.rotate_point(
            p, (tuple(scale * x for x in direction), angle)
        )
        wanted = rodrigues(0 if a == 0 else 1, direction, p)
    else:
        result = m.Quaternion.rotate_point(p, q)
        wanted = rodrigues(a, u, p)
    if len(result) != 3:
        return result, "wrong"
    return result, combine(exact(x, y) for x, y in zip(result, wanted, strict=True))


def observe(m, case):
    fn = stencils if case["family"] == "stencils" else rotations
    try:
        result, status = fn(m, case)
    except NotImplementedError as exc:
        return {"status": "declined", "bytes": f"{type(exc).__name__}: {exc}"}
    except Exception as exc:  # noqa: BLE001 - record producer failures without counting them as declines
        return {"status": "error", "bytes": f"{type(exc).__name__}: {exc}"}
    return {"status": status, "bytes": str(result), "structure": m.srepr(result)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("backend", choices=("native", "dialect", "reference"))
    parser.add_argument("output", type=Path)
    parser.add_argument("--extension", type=Path)
    args = parser.parse_args()
    import sympy

    if args.backend == "reference" and sympy.__version__ != "1.14.0":
        parser.error(f"expected pinned SymPy 1.14.0, got {sympy.__version__}")
    if args.extension:
        key = "sympy_bela._sympy_bela"
        spec = importlib.util.spec_from_file_location(key, args.extension)
        if spec is None or spec.loader is None or key in sys.modules:
            parser.error(f"cannot load isolated extension {args.extension}")
        module = importlib.util.module_from_spec(spec)
        sys.modules[key] = module
        spec.loader.exec_module(module)
    m, activate = producer_backend(args.backend)
    counts = Counter()
    with args.output.open("w", encoding="utf-8") as out:
        for case in generate():
            with activate():
                row = observe(m, case)
            counts[case["family"], case["model"], row["status"]] += 1
            print(json.dumps(case | row, sort_keys=True), file=out, flush=True)
    for key, value in sorted(counts.items()):
        print(*key, value)


if __name__ == "__main__":
    main()
