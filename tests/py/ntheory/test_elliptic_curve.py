"""``sympy_bela.ntheory.elliptic_curve`` against SymPy's: the group law, point
orders, torsion points and invariants (the arithmetic runs in Rust)."""

import inspect

import pytest
import sympy.ntheory.elliptic_curve as sym
import sympy_bela.sympy.ntheory.elliptic_curve as rs

CURVES = [
    ((-1, 9), {}),
    ((0, 1), {}),
    ((-2731, -55146, 1, 0, 1), {}),
    ((0, 17), {}),
    ((-4, 0), {}),
    ((-43, 166), {}),
    ((1, 1), {"modulus": 5}),
    ((2, 3), {"modulus": 13}),
    ((1, 0, 1, 1, 1), {"modulus": 7}),
    ((1, 1, 0, 1), {"modulus": 3}),
    ((1, 1, 1), {"modulus": 2}),
]


def outcome(f):
    try:
        return ("ok", str(f()))
    except Exception as e:  # noqa: BLE001 (the exception is compared)
        return (type(e).__name__, str(e))


def both(fn):
    return outcome(lambda: fn(rs)), outcome(lambda: fn(sym))


@pytest.mark.parametrize(("args", "kw"), CURVES)
def test_invariants(args, kw):
    for attr in ("discriminant", "is_singular", "j_invariant", "characteristic"):
        a, b = both(lambda m, attr=attr: getattr(m.EllipticCurve(*args, **kw), attr))
        if a[0] == "ValueError" and b[0] == "NotInvertible":
            continue  # singular over GF(p): FF's own error type (known gap)
        assert a == b, attr
    a, b = both(lambda m: m.EllipticCurve(*args, **kw).minimal().discriminant)
    assert a == b


@pytest.mark.parametrize(("args", "kw"), CURVES)
def test_torsion_points(args, kw):
    if args == (-2731, -55146, 1, 0, 1):
        # SymPy misses the point of order 2, where y isn't 0.
        assert len(rs.EllipticCurve(*args).torsion_points()) == 2
        return
    a, b = both(lambda m: m.EllipticCurve(*args, **kw).torsion_points())
    assert a == b
    if not kw:
        a, b = both(
            lambda m: [p.order() for p in m.EllipticCurve(*args).torsion_points()]
        )
        assert a == b


@pytest.mark.parametrize(("args", "kw"), [c for c in CURVES if c[1]])
def test_finite_field(args, kw):
    a, b = both(lambda m: sorted(m.EllipticCurve(*args, **kw).points()))
    assert a == b
    # SymPy doesn't count the point at infinity.
    a, b = both(lambda m: m.EllipticCurve(*args, **kw).order + (m is sym))
    assert a == b
    for x in range(4):
        a, b = both(lambda m, x=x: m.EllipticCurve(*args, **kw).points_x(x))
        assert a == b

    def orders(m):
        e = m.EllipticCurve(*args, **kw)
        # SymPy's point orders over GF(97) take minutes; a few points suffice
        pts = sorted(e.points())[:3]
        return [(e(*p).order(), e(*p) * 5, -e(*p)) for p in pts]

    # With a1 or a3 nonzero SymPy's P + (-P) test misses and order() loops
    # forever (on both: the native loop stays interruptible).
    # Over GF(3) SymPy gives (1, -1) on y**2 = x**3 + x**2 + x + 1 the order 3
    # instead of 6: it compares only the y coordinates of -P and 2*P.
    if any(args[2:3]) or any(args[4:5]) or (args, kw["modulus"]) == ((1, 1, 0, 1), 3):
        return
    a, b = both(orders)
    assert a == b


def test_group_law():
    def run(m):
        e = m.EllipticCurve(-1, 9)
        p, q = e(0, 3), e(-1, 3)
        return [p + q, 2 * p + q, -p + q, p - q, p * 0, p * -3, p + p, q * 7]

    a, b = both(run)
    assert a == b

    def coords(m):
        e = m.EllipticCurve(-1, 9)
        r = 2 * e(0, 3) + e(-1, 3)
        return (r.x == 35, r.y == 207, r.z == 1)

    assert both(coords)[0] == ("ok", "(True, True, True)")


def test_errors():
    a, b = both(lambda m: m.EllipticCurve(-1, 9)(1, 1))
    assert a == b
    a, b = both(lambda m: m.EllipticCurve(1, 1, modulus=5).torsion_points())
    assert a == b
    a, b = both(lambda m: m.EllipticCurve(0, 0).j_invariant)
    assert a[0] == b[0] == "ZeroDivisionError"
    a, b = both(lambda m: m.EllipticCurve(1, 1).points())
    assert a == b


def test_points_x_rational():
    # SymPy 1.14 returns solve() dicts here; bela the points (known gap)
    a, _ = both(lambda m: sorted(map(str, m.EllipticCurve(-1, 9).points_x(0))))
    assert a == ("ok", "['(0, -3)', '(0, 3)']")


def coordinates(point):
    return tuple(int(v) for v in (point.x, point.y, point.z))


def test_canonical_fresh_identity_and_tangent_certificate():
    # Generalized Weierstrass inverses and the canonical identity.
    curve = rs.EllipticCurve(0, 0, 0, 1, 1, 0)
    for y in [1, 2, -1]:
        infinity = curve(0, y, 0)
        negative = -infinity
        assert negative is not infinity
        assert coordinates(negative) == (0, 1, 0)
    point = curve(0, 0)
    assert coordinates(-point) == (0, -1, 1)
    assert coordinates(point + -point) == (0, 1, 0)
    # y²+y=x³+x²: tangent at (0,0) is y=0, whose third intersection
    # is (-1,0). Reflection y -> -y-1 certifies 2P=(-1,-1), not infinity.
    assert coordinates(point + point) == (-1, -1, 1)
    assert coordinates(2 * point) == (-1, -1, 1)


@pytest.mark.parametrize("modulus", [2, 3, 5, 7, 11])
@pytest.mark.parametrize(
    "coefficients", [(0, 1, 1, 0, 0), (1, 0, 0, 0, 1), (1, 1, 1, 1, 0)]
)
def test_inverse_against_independent_finite_field_enumeration(modulus, coefficients):
    a1, a2, a3, a4, a6 = coefficients
    curve = rs.EllipticCurve(a4, a6, a1, a2, a3, modulus)
    assert curve.discriminant % modulus != 0
    # Enumerate by the defining equation, without curve.points() or its solver.
    for x in range(modulus):
        for y in range(modulus):
            if (
                y * y + a1 * x * y + a3 * y - x**3 - a2 * x * x - a4 * x - a6
            ) % modulus:
                continue
            point = curve(x, y)
            expected_y = (-y - a1 * x - a3) % modulus
            inverse = curve(x, expected_y)
            negative = -point
            assert coordinates(negative) == (x, expected_y, 1)
            assert coordinates(-negative) == (x, y, 1)
            assert coordinates(point + inverse) == (0, 1, 0)
            assert coordinates(inverse + point) == (0, 1, 0)


def test_point_at_infinity_signature():
    assert inspect.signature(rs.EllipticCurvePoint.point_at_infinity) == (
        inspect.signature(sym.EllipticCurvePoint.point_at_infinity)
    )


@pytest.mark.parametrize("modulus", [0, 5, 7, 11])
def test_point_at_infinity_and_order(modulus):
    def run(m):
        curve = m.EllipticCurve(1, 1, modulus=modulus)
        point = m.EllipticCurvePoint.point_at_infinity(curve)
        return repr(point), str(point.order()), coordinates(point)

    assert run(rs) == run(sym)


@pytest.mark.parametrize("curve", [None, 1, "curve"])
def test_point_at_infinity_invalid_curve(curve):
    def run(m):
        try:
            m.EllipticCurvePoint.point_at_infinity(curve)
        except AttributeError as error:
            return type(error).__name__, str(error)
        pytest.fail("invalid curve accepted")

    assert run(rs) == run(sym)


@pytest.mark.parametrize("args,kwargs", [([], {}), ([1, 2], {}), ([], {"unknown": 1})])
def test_point_at_infinity_binding(args, kwargs):
    def run(m):
        try:
            m.EllipticCurvePoint.point_at_infinity(*args, **kwargs)
        except TypeError as error:
            return type(error).__name__, str(error)
        pytest.fail("invalid arguments accepted")

    assert run(rs) == run(sym)
