"""A scale that vanishes only at exceptional parameters keeps the generic roots."""

import pytest
import sympy_bela.sympy as s

X, Y, Z, K, T = s.symbols("x y z k t")
R = s.Symbol("r", real=True)
M, N = s.symbols("m n", integer=True)


@pytest.mark.parametrize(
    "equation, roots",
    [
        (R * X * (X**4 + 1), 5),
        (R * (X**5 + X), 5),
        ((K + s.log(R)) * (X**4 + Z * X), 4),
        (s.tan((X + M) * (M + N)), 1),
        (s.tan((X**2 + M) * (M + N)), 2),
        (s.sinh(s.exp(X)), 1),
        (s.sinh(1 + 2 * s.exp(X)), 4),
        (X * (Y + s.S.Half) + s.log(X - s.S.Half), 4),
    ],
)
def test_solve_gives_the_generic_roots(equation, roots):
    found = s.solve(equation, X)
    assert len(found) == roots
    values = {R: s.Rational(3, 7), Y: 2, Z: 3, K: s.Rational(1, 5), M: 2, N: 3}
    checked = 0
    for root in found:
        size = complex(equation.subs(X, root).subs(values).evalf(30))
        checked += abs(size) < 1e-20
    # A root of the Lambert form can lie on another branch of the logarithm.
    assert checked == roots or (equation.has(Y) and checked)
