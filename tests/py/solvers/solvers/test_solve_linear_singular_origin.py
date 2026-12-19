"""solve_linear must not read the constant term at a point where the
numerator is singular (T0446 F17): `log(2*x) - log(x)` is log(2) away from
0, but zoo - zoo at 0, which used to turn the root into NaN and `solve`'s
answer into []."""

import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
a = s.Symbol("a", positive=True)


@pytest.mark.parametrize(
    "eq, root",
    [
        (s.log(2 * x) - s.log(2) - s.log(x) + x - 1, 1),
        (s.log(2 * x) - s.log(x) + x - 1, 1 - s.log(2)),
        (s.log(2 * x) - s.log(x) + 2 * x - 1, (1 - s.log(2)) / 2),
        (s.log(a * x) - s.log(a) - s.log(x) + x - 1, 1),
    ],
)
def test_singular_origin_keeps_the_linear_root(eq, root):
    sols = s.solve(eq, x)
    assert sols, eq
    assert any(abs(complex((sol - root).evalf(subs={a: 3}))) < 1e-12 for sol in sols)
    for sol in sols:
        assert abs(complex(eq.subs(x, sol).evalf(subs={a: 3}))) < 1e-12


def test_solve_linear_value_is_finite():
    sym, value = s.solve_linear(s.log(2 * x) - s.log(x) + x - 1, symbols=[x])
    assert sym == x
    assert value.is_finite
