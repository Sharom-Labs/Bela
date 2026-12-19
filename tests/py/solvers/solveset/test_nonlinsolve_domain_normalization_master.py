"""#28664: normalize inexact numeric coefficients before exact Groebner work."""

import pytest
import sympy_bela.sympy as s
from mpmath.ctx_mp import MPContext


def equations(a):
    x, y = s.symbols("x y")
    return (
        x,
        y,
        [
            x**2 * (y - a) ** 2 - s.sin(s.pi / 8) * s.sqrt(a**2),
            (x - 1) ** 2 * y**2 - a**2,
        ],
    )


def test_complete_original_nonlinsolve_issue_28646():
    x, y, system = equations(0.508793242825092)
    expected = [
        (-1.46090514484456, 0.206750448667629),
        (-0.523599958428888, -0.333941491669343),
        (0.343659735308009, -0.775197363617209),
        (0.593645451108387, 1.25209190893042),
        (1.65634026469208, 0.77519736361721),
        (2.52359995842889, 0.333941491669342),
        (
            0.433629846868413 - 0.82415098716298 * s.I,
            0.28816530685116 - 0.419322453336153 * s.I,
        ),
        (
            0.433629846868413 + 0.82415098716298 * s.I,
            0.28816530685116 + 0.419322453336153 * s.I,
        ),
    ]
    result = s.nonlinsolve(system, x, y)
    assert len(result) == 8
    assert all(
        abs(result.args[i][j] - expected[i][j]) < 1e-9
        for i in range(8)
        for j in range(2)
    )


@pytest.mark.parametrize("value", [0.375, 0.508793242825092, 1.25])
def test_all_eight_solutions_against_independent_quadratic_branches(value):
    mp = MPContext()
    mp.dps = 70
    a = mp.mpf(value)
    square = mp.mpf(value**2)  # preserve the original Python literal operation
    r = mp.sqrt(square)
    b = mp.sqrt(mp.sin(mp.pi / 8) * r)
    expected = []
    # x(y-a)=sign*b and (x-1)y=other*r. Eliminating y gives
    # a*x²+(sign*b-other*r-a)*x-sign*b=0, four quadratic branches.
    for sign in [-1, 1]:
        for other in [-1, 1]:
            linear = sign * b - other * r - a
            radical = mp.sqrt(linear**2 + 4 * a * sign * b)
            for direction in [-1, 1]:
                x = (-linear + direction * radical) / (2 * a)
                expected.append((complex(x), complex(a * x - other * r + sign * b)))
    x, y, system = equations(value)
    actual = [tuple(complex(v) for v in point) for point in s.nonlinsolve(system, x, y)]
    assert len(actual) == 8
    for target in expected:
        matches = [
            point
            for point in actual
            if max(abs(v - w) for v, w in zip(point, target, strict=True)) < 1e-8
        ]
        assert len(matches) == 1
        xx, yy = matches[0]
        assert abs(xx**2 * (yy - value) ** 2 - complex(mp.sin(mp.pi / 8) * r)) < 1e-8
        assert abs((xx - 1) ** 2 * yy**2 - value**2) < 1e-8
