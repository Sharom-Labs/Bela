"""The slope of this equation has long closed forms, and the method that uses
them has to stop at its limit, so that another one gets its turn."""

from sympy_bela.sympy import Function, Rational, Symbol, dsolve, sqrt

x = Symbol("x")
y = Function("y")(x)


def test_lines_with_a_root_in_the_slope():
    slope = y.diff(x)
    equation = y - x * slope - 1 / sqrt(1 + slope**2)
    solutions = dsolve(equation, y)
    if not isinstance(solutions, list):
        solutions = [solutions]
    value = Rational(3, 4)
    lines = [s.rhs.subs("C1", value) for s in solutions if s.lhs == y]
    assert any((line - value * x - Rational(4, 5)).simplify() == 0 for line in lines)
