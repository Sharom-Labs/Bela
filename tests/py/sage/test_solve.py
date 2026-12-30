"""`solve` with `algorithm="bela"`. Run with `just test-sage`."""

# The fixture `bela` is imported by name.
# ruff: noqa: F401, F811

import pytest

from tests.py.sage._support import bela, close, number  # isort:skip
from sage.all import (
    QQ,
    SR,
    RealField,
    assume,
    assumptions,
    cos,
    exp,
    function,
    lambert_w,
    pi,
    sin,
    solve,
    sqrt,
)

x, y, a = SR.var("x, y, a")
f = function("f")


def values(solutions, variable=x):
    assert all(s.lhs() is variable or s.lhs() == variable for s in solutions)
    return [s.rhs() for s in solutions]


def check_values(solutions, expected):
    found = [number(v) for v in values(solutions)]
    assert len(found) == len(expected)
    for value in expected:
        assert any(close(value, v) for v in found)


@pytest.mark.parametrize(
    ("equation", "expected"),
    [
        (3 * x**2 - 5 * x - 2 == 0, [-1 / 3, 2]),
        (x**3 == 27, [3, -1.5 + 1.5j * 3**0.5, -1.5 - 1.5j * 3**0.5]),
        (x**2 == -9, [3j, -3j]),
        (sqrt(x) == -1, []),
        ((x**2 - 4) / (x - 2) == 0, [-2]),
        (exp(x) == 0, []),
    ],
)
def test_finitely_many_solutions(bela, equation, expected):
    check_values(solve(equation, x, **bela), expected)
    check_values(equation.solve(x, **bela), expected)
    check_values(solve(equation, [x], **bela), expected)
    check_values(solve(equation, **bela), expected)


def test_real_solutions(bela):
    check_values(solve(x**3 == 27, x, domain="real", **bela), [3])
    check_values(solve(abs(x - 4) == 9, x, domain="real", **bela), [-5, 13])
    assume(x, "real")
    check_values(solve(abs(x - 4) == 9, x, **bela), [-5, 13])
    assert solve(x**2 == -9, x, **bela) == []


def test_assumptions(bela):
    assume(x > 0)
    check_values(solve(x**2 == 49, x, **bela), [7])
    [[low, high]] = solve(x**2 < 30, x, **bela)
    assert str(low) == "x > 0" and str(high) == "x < sqrt(30)"


def test_integer_solutions(bela):
    assume(x, "integer")
    check_values(solve(2 * x**2 - 7 * x + 3 == 0, x, **bela), [3])
    check_values(solve(x**2 < 5, x, **bela), [-2, -1, 0, 1, 2])


def test_an_imaginary_variable_has_no_order(bela):
    assume(x, "imaginary")
    assert solve(x**2 < 30, x, **bela) == [x**2 < 30]


@pytest.mark.parametrize("equation", [cos(x) == QQ(-1) / 2, exp(3 * x) == 5])
def test_infinitely_many_solutions(bela, equation):
    found = []
    for value in values(solve(equation, x, **bela)):
        [parameter] = value.variables()
        found += [number(value.subs({parameter: j})) for j in range(-6, 7)]
    for value in found:
        assert close(number(equation.lhs(), x=value), number(equation.rhs()), 1e-8)
    assert assumptions() == []
    if equation.lhs() == cos(x):
        expected = [
            s * 2.0943951023931953 + 6.283185307179586 * j
            for s in (1, -1)
            for j in (-2, -1, 0, 1, 2)
        ]
    else:
        expected = [0.5364793041447 + 2.0943951023931953j * j for j in range(-4, 5)]
    for value in expected:
        assert any(close(value, v, 1e-9) for v in found)


def test_parameters(bela):
    [value] = values(solve(a * x + 7 == 0, x, **bela))
    assert bool(value == -7 / a)
    for value in values(solve(a * x**2 + x + 1 == 0, x, **bela)):
        assert close(number((a * value**2 + value + 1), a=1.3), 0)
    # Not known to be all of them.
    equation = x**6 + a * x + 1 == 0
    assert solve(equation, x, **bela) == [equation]


def texts(solutions):
    return [[str(relation) for relation in piece] for piece in solutions]


def test_inequalities(bela):
    assert texts(solve(x**2 - 2 * x - 15 < 0, x, **bela)) == [["x > -3", "x < 5"]]
    assert texts(solve((x - 1) / (x - 8) >= 0, x, **bela)) == [["x <= 1"], ["x > 8"]]
    assert solve(x**2 + 5 < 0, x, **bela) == []
    assert [str(s) for s in solve(x**2 + 5 > 0, x, **bela)] == ["x < +Infinity"]
    # An isolated point stands beside the intervals.
    assert texts(solve(x**2 * (x - 1) >= 0, x, **bela)) == [["x == 0"], ["x >= 1"]]


def test_equations_that_remain(bela):
    equation = x * exp(x) == 3
    first, rest = solve(equation, x, **bela)
    assert bool(first.rhs() == lambert_w(3)) and str(rest) == str(equation)
    for equation in (cos(x) == 2 * x, f(x) == 3):
        assert [str(s) for s in solve(equation, x, **bela)] == [str(equation)]


def test_roots_without_radicals(bela):
    found = [number(v) for v in values(solve(x**5 - x - 3 == 0, x, **bela))]
    assert len(found) == 5
    assert all(close(v**5 - v - 3, 0, 1e-9) for v in found)
    assert all(abs(v - w) > 0.1 for i, v in enumerate(found) for w in found[:i])


def test_every_number(bela):
    [relation] = solve(2 * x == x + x, x, **bela)
    assert bool(relation)


@pytest.mark.parametrize(
    ("system", "expected"),
    [
        ([x + 2 * y == 11, 3 * x - y == 5], [(3, 4)]),
        ([x + 2 * y == 11, x + 2 * y == 12], []),
        ([x**2 + y**2 == 25, y == x + 1], [(-4, -3), (3, 4)]),
        ([x**2 + y**2 == 25, y == x + 1, x > 0], [(3, 4)]),
        ([1 / x + y == 2, x == y], [(1, 1)]),
        ([True, x == 3, y == 1], [(3, 1)]),
        ([False, x == 3, y == 1], []),
    ],
)
def test_systems(bela, system, expected):
    found = [
        tuple(relation.rhs() for relation in solution)
        for solution in solve(system, x, y, **bela)
    ]
    assert sorted(found) == sorted(expected)


def test_a_system_with_free_variables(bela):
    [[first, second]] = solve([x + y == 3], x, y, **bela)
    assert bool(first.rhs() + second.rhs() == 3)
    system = [sin(x) == y, y == x / 2]
    assert texts(solve(system, x, y, **bela)) == [[str(e) for e in system]]


def test_dictionaries(bela):
    found = solve(3 * x**2 - 5 * x - 2 == 0, x, solution_dict=True, **bela)
    assert sorted(s[x] for s in found) == [QQ(-1) / 3, 2]
    [found] = solve([x + 2 * y == 11, 3 * x - y == 5], x, y, solution_dict=True, **bela)
    assert found == {x: 3, y: 4}
    for equation in (x**2 < 11, cos(x) == 2 * x):
        with pytest.raises(ValueError):
            solve(equation, x, solution_dict=True, **bela)


def test_errors(bela):
    for error, arguments, options in (
        (ValueError, (x**2 == 7, 7), {}),
        (TypeError, (x**2 == 7, x), {"nosuch": 3}),
        (ValueError, (x**2 == 7, x), {"domain": "rational"}),
        (ValueError, (x**2 == 7, x + y), {}),
        (ValueError, (x == y,), {}),
        (ValueError, ([], x), {}),
        (ValueError, (x**2 == 7, x), {"multiplicities": True}),
        (ValueError, (x**2 == 7, x), {"explicit_solutions": True}),
        (ValueError, (x**2 == 7, x), {"to_poly_solve": True}),
    ):
        with pytest.raises(error):
            solve(*arguments, **options, **bela)


def test_real_solutions_of_a_system(bela):
    system = [x**2 + y**2 == 1, x**4 == 1]
    found = solve(system, x, y, domain="real", **bela)
    assert sorted(found, key=str) == [[x == -1, y == 0], [x == 1, y == 0]]
    assert solve([x**2 == -1, y == x], x, y, domain="real", **bela) == []


def test_numbers_with_many_digits(bela):
    field = RealField(100)
    found = values(solve(x**2 == field(2), x, **bela))
    root = field(2).sqrt()
    assert sorted(v.pyobject() for v in found) == [-root, root]
    [value] = values(solve(a * x == field(2).sqrt(), x, **bela))
    assert abs(value.subs(a=1).n(100) - field(2).sqrt()) < field(2) ** -98
    [value] = values(solve(x**5 - x == field(3), x, domain="real", **bela))
    assert abs((value**5 - value).n(100) - 3) < field(2) ** -90


def test_solutions_on_a_grid(bela):
    """No sign change without a solution next to it."""
    for body in (x**4 - 5 * x**2 + x + 2, (x - pi) * (x**2 - 3), x**3 - 6 * x + 1):
        found = [number(v) for v in values(solve(body == 0, x, domain="real", **bela))]
        assert all(close(number(body, x=v), 0, 1e-8) for v in found)
        grid = [-4 + j / 50 + 0.0013 for j in range(400)]
        heights = [number(body, x=t).real for t in grid]
        for t, low, high in zip(grid, heights, heights[1:], strict=False):
            if low * high < 0:
                assert any(t <= v.real <= t + 0.02 for v in found)
