"""Exact coordinate, SI and equilibrium witnesses, not engine comparisons."""

import sympy as S


class Wrong(ValueError):
    pass


class Decline(ValueError):
    pass


def wire(value):
    return S.sympify(value, locals={"TupleArg": S.Tuple})


def expected(case):
    group, op = case.op.split(":")
    a, b, c, d = map(S.Integer, case.args)
    if group == "geo":
        sign = 1 if c % 2 else -1
        data = {
            "hull": ((0, 0), (a, 0), (a, b), (0, b)),
            "area": sign * a * b,
            "centroid": (c + a / 2, d + b / 2),
            "moments": (sign * a * b**3 / 12, sign * b * a**3 / 12, 0),
            "concave": S.false,
            "concave_polygon": S.false,
            "line_cross": ((a / 2, b / 2),),
            "segment_distance": b * b + (c - min(a, max(0, c))) ** 2,
            "polygon_encloses": S.true if 0 < c < a and 0 < d < b else S.false,
            "circle_inside": S.true if b < a else S.false,
            "circle_intersection": ((c - a, d), (c + a, d)),
            "ellipse_inside": S.true if (c / a) ** 2 + (d / b) ** 2 < 1 else S.false,
            "ellipse_tangent": ((3 / (5 * a), 4 / (5 * b), -1),),
            "plane_hit": ((a, 0, b - a / 2),),
            "plane_distance": (c + 2 * d + 2 * (a - b)) ** 2 / 9,
            "plane_parallel": S.true,
            "plane_contains": S.true,
            "line3d_distance": (c - a) ** 2 + d * d,
        }
        return data[op]
    if group in ("vector", "pv"):
        kind, task = op.split("_", 1) if group == "vector" else ("cartesian", op)
        x = 2
        y, z = (S.pi / 2, 3) if group == "vector" else (3, 4)
        if kind == "cartesian":
            return {
                "gradient": (a * y + 2 * c * x, a * x + b * z, b * y),
                "potential": (a * y + 2 * c * x, a * x + b * z, b * y),
                "conservative": S.true,
                "divergence": 0,
                "curl": ((c - b) * x, (a - c) * y, (b - a) * z),
                "laplacian": 2 * c,
                "divcurl": 0,
                "curlgrad": (0, 0, 0),
                "transform": (x, y, z) if group == "vector" else (-b, a, c),
            }[task]
        # Orthogonal coordinate scale factors h=(1,r,1) and (1,r,r sin(theta)).
        if kind == "cylindrical":
            return {
                "gradient": (4 * a + 12 * b, 0, 0),
                "divergence": 2 * a + 6 * b,
                "curl": (0, -d, 2 * c),
                "laplacian": 4 * a + 18 * b,
                "divcurl": 0,
                "curlgrad": (0, 0, 0),
                "transform": (0, 2, 3),
            }[task]
        return {
            "gradient": (4 * a + 12 * b, 0, 0),
            "divergence": 3 * a + 8 * b,
            "curl": (0, -2 * d, 2 * c),
            "laplacian": 6 * a + 24 * b,
            "divcurl": 0,
            "curlgrad": (0, 0, 0),
            "transform": (2 * S.cos(3), 2 * S.sin(3), 0),
        }[task]
    if group == "units":
        return {
            "kmh": 5 * a / 18,
            "inch": 127 * a / 5000,
            "newton": a,
            "cgs": a * 10**5,
            "light": 299792458,
            "planck": S.Rational(662607015, 10**42),
            "prefix": S.Rational(1, 1000),
            "dimension": S.true,
            "inconsistent": S.true,
        }[op]
    # Upward reactions satisfy R+S=b and S*a=b*c. The sign convention
    # of shear and moment is minus the external force/moment to the left.
    right = b * c / a
    left = b - right
    if op == "reactions":
        return left, right
    xs = (c / 2, (c + a) / 2, a + 1)
    loads = ((0, left), (c, -b), (a, right))
    return tuple(
        -sum(f * ((x - at) if op == "moment" else 1) for at, f in loads if x >= at)
        for x in xs
    )


def equal(x, y):
    if isinstance(y, (tuple, S.Tuple)):
        return (
            isinstance(x, S.Tuple)
            and len(x) == len(y)
            and all(equal(a, b) for a, b in zip(x, y))
        )
    if y in (S.true, S.false):
        return x == y
    if not isinstance(x, S.Expr):
        return False
    return S.expand(x - y) == 0


def check(case, value):
    y = expected(case)
    if case.op == "units:planck" and isinstance(value, S.Float):
        # The pinned public carrier is binary64; verify the rounded number
        # against the exact SI decimal, not another engine's decimal string.
        match = abs(S.Rational(value) - y) <= abs(y) * S.Rational(1, 2**value._prec)
    elif case.op == "geo:hull" and isinstance(value, S.Tuple) and len(value) == 4:
        match = any(equal(value, y[i:] + y[:i]) for i in range(4))
    elif case.op == "geo:circle_intersection" and isinstance(value, S.Tuple):
        match = equal(value, y) or equal(value, y[::-1])
    elif (
        case.op == "geo:ellipse_tangent"
        and isinstance(value, S.Tuple)
        and len(value) == 1
        and isinstance(value[0], S.Tuple)
        and len(value[0]) == 3
    ):
        A, B, C = value[0]
        match = C != 0 and equal(S.Tuple(-A / C, -B / C, -1), y[0])
    else:
        match = equal(value, y)
    if not match:
        raise Wrong(f"{value!s} != {y!s}")
    return "exact coordinate, SI or statics identity"
