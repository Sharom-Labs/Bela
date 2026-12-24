"""pdsolve writes a variable, not a root of its power."""

import sympy_bela.sympy as s

x, y = s.symbols("x y")
u = s.Function("u")(x, y)


def test_solution_holds_for_negative_values():
    equation = y**2 * u.diff(x) + x * u.diff(y) - x * (u - 2 * y)
    solution = s.pdsolve(equation).rhs
    assert not any(p.exp.is_Rational and p.exp.q == 3 for p in solution.atoms(s.Pow))
    (free,) = solution.atoms(s.core.function.AppliedUndef)
    special = solution.replace(free.func, s.sin)
    residual = equation.subs(u, special).doit()
    for point in ({x: 0.7, y: -1.3}, {x: -0.4, y: 0.9}):
        assert abs(complex(residual.subs(point).n())) < 1e-10
