"""pdsolve for linear equations of the second and third order."""

import pytest
import sympy_bela.sympy as s
from pde_checking import U, check, f, g, t, u, x, y

F, G, H = s.symbols("F G H", cls=s.Function)
a, k, L = s.symbols("a k L")
V = u(x, t)


@pytest.mark.parametrize(
    ("equation", "functions"),
    [
        (U.diff(x, 2) - 4 * U.diff(y, 2), {F, G}),
        (U.diff(x, 2) + U.diff(y, 2), {F, G}),
        (U.diff(x, 2) - 4 * U.diff(x, y) + 4 * U.diff(y, 2), {F, G}),
        (U.diff(x, y) + U.diff(x) + U.diff(y) + U - s.exp(2 * x + y), {F, G}),
        (U.diff(x, 2) - U.diff(y, 2) - x * y, {F, G}),
        (U.diff(x, 2) - U.diff(y, 2) - s.exp(x + y), {F, G}),
        (U.diff(x, 3) - 3 * U.diff(x, 2, y) + 2 * U.diff(x, y, 2), {F, G, H}),
        (x * U.diff(x, y) + 2 * U.diff(y) - y**2, {F, G}),
        (U.diff(x, y) + y * U.diff(x, 2), {F, G}),
    ],
)
def test_general_solution(equation, functions):
    (solution,) = check(equation)
    assert {h.func for h in solution.rhs.atoms(s.Function)} >= functions


def slope(function, variable, value):
    return s.Subs(function.diff(variable), variable, value)


def test_dalembert():
    data = {u(x, 0): f(x), slope(V, t, 0): g(x)}
    solution = s.pdsolve(V.diff(t, 2) - a**2 * V.diff(x, 2), V, ics=data)
    left, right = x - a * t, x + a * t
    integral = s.Integral(g(x), (x, left, right)) / (2 * a)
    assert solution.rhs == f(left) / 2 + f(right) / 2 + integral


def coefficient(solution, number):
    """The term with this number, and what stands outside the sum."""
    (total,) = solution.rhs.atoms(s.Sum)
    n = total.limits[0][0]
    return total.function.subs(n, number), solution.rhs - total


def test_heat_on_an_interval():
    heat = V.diff(t) - k * V.diff(x, 2)
    ends = {u(0, t): 0, u(1, t): 0}
    solution = s.pdsolve(heat, V, ics={**ends, u(x, 0): x * (1 - x)})
    for number in (1, 2, 3):
        term, outside = coefficient(solution, number)
        assert outside == 0
        assert s.simplify(heat.subs(V, term).doit()) == 0
        wave = s.sin(number * s.pi * x)
        expected = 2 * s.integrate(s.expand(x * (1 - x) * wave), (x, 0, 1))
        assert s.simplify(term.subs(t, 0) - expected * wave) == 0


def test_insulated_ends_keep_the_mean():
    ends = {slope(V, x, 0): 0, slope(V, x, 2): 0}
    solution = s.pdsolve(V.diff(t) - k * V.diff(x, 2), V, ics={**ends, u(x, 0): x})
    assert coefficient(solution, 1)[1] == 1


def test_data_that_are_eigenfunctions_give_a_finite_sum():
    data = {u(0, t): 0, u(s.pi, t): 0, u(x, 0): s.sin(x) + 3 * s.sin(2 * x)}
    solution = s.pdsolve(V.diff(t) - k * V.diff(x, 2), V, ics=data)
    expected = s.exp(-k * t) * s.sin(x) + 3 * s.exp(-4 * k * t) * s.sin(2 * x)
    assert solution.rhs == expected


def test_laplace_on_a_rectangle():
    data = {u(0, y): 0, u(1, y): 0, u(x, 0): 0, u(x, 2): s.sin(s.pi * x)}
    solution = s.pdsolve(U.diff(x, 2) + U.diff(y, 2), U, ics=data)
    expected = s.sin(s.pi * x) * s.sinh(s.pi * y) / s.sinh(2 * s.pi)
    assert solution.rhs == expected


def test_what_has_no_method_is_refused():
    with pytest.raises(NotImplementedError):
        s.pdsolve(U.diff(x, y) - U)
    # Heat backward in time.
    data = {u(0, t): 0, u(1, t): 0, u(x, 0): x}
    with pytest.raises(NotImplementedError):
        s.pdsolve(V.diff(t) + V.diff(x, 2), V, ics=data)


def test_the_modulus_of_complex_data_has_no_corner():
    slope = V.diff(x)
    ends = {slope.subs(x, 0): 0, slope.subs(x, 1): 0}
    data = {**ends, u(x, 0): s.Abs(x - s.I)}
    solution = s.pdsolve(V.diff(t) - k * V.diff(x, 2), V, ics=data).rhs
    (mean,) = [e for e in s.Add.make_args(solution) if not e.has(s.Sum)]
    # The integral of sqrt(x**2 + 1) from 0 to 1 is (sqrt(2) + asinh(1))/2.
    assert abs(complex(s.N(mean)) - 1.147793574696319) < 1e-9
