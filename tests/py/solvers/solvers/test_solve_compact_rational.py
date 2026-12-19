"""Rational equations with shared denominators still enforce their original poles."""

import sympy_bela.sympy as s
import pytest


@pytest.mark.slow
def test_symbolic_circle_system_satisfies_original_rational_rows():
    x, y, r = s.symbols("x y r")
    a = s.symbols("a:3")
    b = s.symbols("b:3")
    k = s.symbols("k:3")
    rows = [
        (ki * (x - ai) / (r + ki)) ** 2 + (ki * (y - bi) / (r + ki)) ** 2 - ki**2
        for ai, bi, ki in zip(a, b, k, strict=True)
    ]
    solutions = s.solve(rows, (x, y, r), dict=True)
    assert len(solutions) == 2
    for radii in [(1, 2, 1), (2, 3, 4)]:
        values = dict(zip(a + b + k, (0, 4, 1, 0, 0, 3) + radii, strict=True))
        roots = [
            tuple(complex(root[v].subs(values).evalf(30)) for v in (x, y, r))
            for root in solutions
        ]
        assert abs(roots[0][2] - roots[1][2]) > 1e-3
        for cx, cy, radius in roots:
            for idx, ki in enumerate(radii):
                assert abs(radius + ki) > 1e-3
                assert ((cx - values[a[idx]]) ** 2 + (cy - values[b[idx]]) ** 2) / (
                    radius + ki
                ) ** 2 == pytest.approx(1)
