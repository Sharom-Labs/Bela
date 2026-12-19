"""Seed 164, case 298: a principal tangent interval is not its truth set."""

import sympy_bela.sympy as sr


def compact_witness(x):
    return sr.Piecewise((0, sr.tan(x) >= 0), (x, True))


def original_witness(x, y, k, z):
    branch = sr.Piecewise((5 * y / 3, sr.tan(x) >= sr.pi), (sr.Abs(x), True))
    return 12 + 6 * k / z / y + branch


def test_simplification_preserves_values_across_tangent_periods():
    x = sr.Symbol("x")
    expression = compact_witness(x)
    matrix = sr.ImmutableMatrix([[expression, x]])
    results = (
        sr.simplify(expression),
        expression.simplify(),
        sr.simplify(matrix)[0, 0],
        matrix.simplify()[0, 0],
        sr.simplify(expression, bela={"full_simplify": True}),
    )
    for period in (-2, -1, 0, 1, 2):
        for angle, use_zero in ((sr.pi / 4, True), (-sr.pi / 4, False)):
            at = angle + period * sr.pi
            assert expression.subs(x, at) == (0 if use_zero else at)
            for result in results:
                assert result.subs(x, at) == expression.subs(x, at)


def test_simplification_preserves_the_original_off_period_value():
    x, y, z = sr.symbols("x y z")
    k = sr.Symbol("k", integer=True)
    expression = original_witness(x, y, k, z)
    # tan(atan(4) - pi) = 4 > pi, so the first branch contributes 5.
    values = {x: sr.atan(4) - sr.pi, y: 3, k: 0, z: 1}
    assert sr.simplify(expression).subs(values) == 17


def test_nonperiodic_piecewise_simplification_preserves_values():
    x = sr.Symbol("x")
    ordinary = sr.Piecewise((x**2 + 2 * x + 1, x >= 0), (x + x, True))
    revised = sr.simplify(ordinary)
    for at in (-2, 0, 2):
        assert ordinary.subs(x, at) == revised.subs(x, at)
    assert sr.simplify(sr.tan(x) ** 2 + 1) == sr.cos(x) ** -2
