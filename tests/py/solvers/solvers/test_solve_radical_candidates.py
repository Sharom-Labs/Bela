"""Candidate checking after eliminating principal radicals."""

import random
from time import perf_counter

import pytest
from hypothesis import given, strategies as st
from mpmath import mp

import sympy_bela.sympy as s


@given(
    shift=st.integers(-3, 3),
    slope=st.integers(-2, 2),
    distance=st.integers(-7, 7).filter(bool),
)
def test_radical_system_roots_satisfy_the_original_equations(shift, slope, distance):
    x, y, p = s.symbols("x y p")
    t = x - shift
    # C is a distance |p| perpendicular to the line. In each direction the
    # original (unsquared) equation has radial distance 4*|p|/3.
    radius2 = t**2 + y**2
    eqs = (s.sqrt(p**2) + s.sqrt(radius2 + p**2) - 2 * s.sqrt(radius2), y - slope * t)
    roots = s.solve(eqs, x, y, dict=True)
    assert len(roots) == 2
    point = {p: distance}
    directions = []
    for root in roots:
        px, py = (float(root[k].subs(point).evalf(25)) for k in (x, y))
        radius = ((px - shift) ** 2 + py**2) ** 0.5
        assert abs(distance) + (radius**2 + distance**2) ** 0.5 == pytest.approx(
            2 * radius
        )
        assert py == pytest.approx(slope * (px - shift))
        directions.append(px - shift)
    assert directions[0] * directions[1] < 0


@pytest.mark.slow
def test_distance_ratio_system_rejects_the_extraneous_endpoint():
    x, y, a, b, c, d, e, f = s.symbols("x y a b c d e f")
    start = s.sqrt((c - a) ** 2 + (d - b) ** 2)
    circle = (
        start
        + s.sqrt((x - c) ** 2 + (y - d) ** 2)
        - 2 * s.sqrt((x - a) ** 2 + (y - b) ** 2)
    )
    line = (y - b) * (e - a) - (x - a) * (f - b)
    roots = s.solve((circle, line), x, y, dict=True)
    assert len(roots) == 2

    rng = random.Random(51407938)
    for _ in range(8):
        ax, ay, cx, cy, ex, ey = rng.sample(range(-12, 13), 6)
        point = dict(zip((a, b, c, d, e, f), (ax, ay, cx, cy, ex, ey), strict=True))
        distance = ((cx - ax) ** 2 + (cy - ay) ** 2) ** 0.5
        parameters = []
        for root in roots:
            px, py = (float(root[k].subs(point).evalf(25)) for k in (x, y))
            radius = ((px - ax) ** 2 + (py - ay) ** 2) ** 0.5
            assert distance + ((px - cx) ** 2 + (py - cy) ** 2) ** 0.5 == pytest.approx(
                2 * radius
            )
            assert (py - ay) * (ex - ax) == pytest.approx((px - ax) * (ey - ay))
            parameters.append((px - ax) / (ex - ax))
        assert parameters[0] * parameters[1] < 0


@pytest.fixture(scope="module")
def rational_square_root_cubic():
    x, y, a, b, c = s.symbols("x y a b c")
    u = s.sqrt(x * y)
    residual = (a * (x + y) + b * u) / ((x + y) * u) - c
    return (x, y, a, b, c), residual, s.solve(residual, x)


@given(
    y0=st.integers(1, 6),
    w0=st.integers(1, 7),
    a0=st.integers(1, 4),
    b0=st.integers(1, 7),
)
def test_rational_cubic_keeps_only_principal_square_root_candidates(
    rational_square_root_cubic, y0, w0, a0, b0
):
    (x, y, a, b, c), residual, candidates = rational_square_root_cubic
    expected = s.Rational(w0**2, y0)
    c0 = s.Rational(a0, w0) + b0 / (expected + y0)
    point = {y: y0, a: a0, b: b0, c: c0}
    # The other two w-roots have positive product and negative sum because
    # c0 > a0/w0. Both are outside the principal square-root range.
    values = []
    for candidate in candidates:
        if candidate.func is s.Piecewise:
            value, guard = candidate.args[0]
            if not closed_region(guard.xreplace(point)):
                continue
        else:
            value = candidate
        value = value.xreplace(point)
        values.append(complex(value.evalf(22)))
        check = residual.subs(point).subs(x, value)
        assert abs(complex(check.evalf(22))) < 1e-12
    assert values == pytest.approx([float(expected)])


@pytest.mark.slow
@pytest.mark.parametrize(
    ("point", "expected"),
    [
        ((4, 9, 4, s.Rational(1, 2), s.Rational(1, 10)), (1.7816588440784185,)),
        ((3, 7, 2, s.Rational(4, 5), -s.Rational(1, 7)), ()),
        (
            (2 + s.I, 3 - s.I, 2 - s.I, s.Rational(1, 2), s.Rational(1, 10) + s.I / 7),
            (
                0.9103020280730512 - 0.3752488447919581j,
                -1.1385914659807312 + 0.029601724882230875j,
            ),
        ),
    ],
)
def test_distance_difference_solves_on_the_principal_branch(point, expected):
    # Stack Overflow q73953741. Expected roots were independently computed
    # at 50 digits and checked in the original, unsquared equation.
    x, y, x_0, y_0, x_new, y_new, t, f = s.symbols("x y x_0 y_0 x_new y_new t f")
    u = s.sqrt(x * y)
    distance = (2 * (1 - t) * u + t * (x + y)) / (2 * (x + y) * u)
    delta = distance.subs([(x, x_new), (y, y_new)]) - distance.subs(
        [(x, x_0), (y, y_0)]
    )
    candidates = s.solve(s.Eq(delta, f), x_new)
    parameters = (x_0, y_0, y_new, t, f)
    actual = []
    with mp.workdps(40):
        numeric = [
            mp.mpc(str(s.re(v).evalf(40)), str(s.im(v).evalf(40))) for v in point
        ]
        check = s.lambdify((x_new, *parameters), delta - f, "mpmath")
        for candidate in candidates:
            value = s.lambdify(parameters, candidate, "mpmath")(*numeric)
            if mp.isnan(value):
                continue
            assert abs(check(value, *numeric)) < mp.mpf("1e-30")
            actual.append(complex(value))
    assert len(actual) == len(expected)
    for value in expected:
        assert any(abs(v - value) < 1e-12 for v in actual)


def closed_region(condition):
    if condition is s.S.true or condition is s.S.false:
        return bool(condition)
    if condition.func is s.And:
        return all(closed_region(arg) for arg in condition.args)
    if condition.func is s.Or:
        return any(closed_region(arg) for arg in condition.args)
    value = complex((condition.lhs - condition.rhs).evalf(25))
    if condition.func is s.Eq:
        return abs(value) < 1e-12
    if condition.func is s.Ne:
        return abs(value) > 1e-12
    assert abs(value.imag) < 1e-12
    if condition.func is s.Gt:
        return value.real > 1e-12
    if condition.func is s.Ge:
        return value.real >= -1e-12
    raise AssertionError(f"Unexpected range guard: {condition}")


def test_piecewise_cubic_keeps_domain_guards_on_the_radicals():
    q, a, b, c, d, e, h = s.symbols("q a b c d e h")
    numerator = q**3 + a * q**2 + b * q + c + (d * s.cos(e) - h * s.sin(e)) * q**2
    guard = s.Ne(q**2 * (q - 1) * a, 0) & s.Ne(b, 0)
    equation = s.Piecewise((numerator / (q * (q - 1) ** 2), guard), (s.nan, True))
    start = perf_counter()
    roots = s.solve(equation, q)
    assert perf_counter() - start < 1.25
    assert len(roots) == 3
    point = {a: -2, b: 1, c: 3, d: 2, e: 0, h: 0}
    for root in roots:
        formula, condition = root.args[0]
        at_point = condition.xreplace(point)
        # A closed complex radical inequality may remain symbolic. Verify
        # its guard separately instead of asking evalf to choose the branch.
        if at_point is not s.S.true:
            assert at_point.func is s.Ne
            assert abs(complex((at_point.lhs - at_point.rhs).evalf(25))) > 0.1
        value = complex(formula.xreplace(point).evalf(25))
        assert abs(value**3 + value + 3) < 1e-12
        assert root.xreplace(point | {b: 0}) is s.nan
