"""A string is one equation for every solver, parsed as `sympify` parses it."""

import pytest
import sympy_bela.sympy as s

x, y = s.symbols("x y")
f = s.Function("f")


@pytest.mark.parametrize(
    "text",
    [
        "x**2 - 4",
        "x^2 - 4",
        "1.5*x**2 - 6.0",
        "Eq(x^2, 4)",
        "x^2 > 4",
        "(x - 1)/(x + 2)",
    ],
)
def test_solve_reads_a_string_as_sympify_does(text):
    expected = s.solve(s.sympify(text), x)
    assert expected
    assert s.solve(text) == s.solve(text, x) == s.solve(text, "x") == expected


class Text(str):
    pass


def test_strings_inside_lists_and_string_subclasses():
    system = ["x + y - 1.5", Text("x - y - 3")]
    assert s.solve(system, "x", "y") == {x: 2.25, y: -0.75}
    assert s.solve(Text("x^2 - 4"), dict=True) == [{x: -2}, {x: 2}]


def test_other_solvers_take_the_same_strings():
    assert s.checksol("x^2 - 4", "x", 2) is True
    assert s.checksol("x^2 - 4", x, 3) is False
    assert s.dsolve("f(x).diff(x) - 2*x", f(x)) == s.Eq(f(x), s.Symbol("C1") + x**2)
    assert s.solveset("x^2 - 4", x) == s.FiniteSet(-2, 2)
