"""`_eval_derivative` and `fdiff` of a user's class come before inherited rules."""

import pytest
import sympy_bela.sympy as s

x, y = s.symbols("x y")


class RealAbs(s.Abs):
    def _eval_derivative(self, symbol):
        (argument,) = self.args
        return argument.diff(symbol) * s.sign(s.conjugate(argument))


class Scaled(s.sin):
    def fdiff(self, argindex=1):
        return 9 * s.cos(self.args[0])


class Plain(s.Function):
    def _eval_derivative(self, symbol):
        return 5 * self.args[0].diff(symbol)


class Untouched(s.sin):
    pass


def test_the_method_of_the_class_decides():
    assert RealAbs(x).diff(x) == s.sign(s.conjugate(x))
    assert (x * RealAbs(2 * x)).diff(x) == RealAbs(2 * x) + 2 * x * s.sign(
        s.conjugate(2 * x)
    )
    assert Plain(x**2).diff(x) == 10 * x
    assert Plain(y).diff(x) == 0


def test_a_partial_derivative_of_the_class_enters_the_chain_rule():
    assert Scaled(x**2).diff(x) == 18 * x * s.cos(x**2)
    assert Untouched(x**2).diff(x) == 2 * x * s.cos(x**2)


def test_a_series_away_from_zero_uses_the_own_derivative():
    at_one = Scaled(x).series(x, 1, 2).removeO()
    assert at_one == Scaled(1) + 9 * s.cos(1) * (x - 1)
    assert Untouched(x).series(x, 1, 2).removeO() == Untouched(1) + (x - 1) * s.cos(1)


def test_an_error_in_the_method_reaches_the_caller():
    class Broken(s.sin):
        def _eval_derivative(self, symbol):
            raise ZeroDivisionError("mine")

    with pytest.raises(ZeroDivisionError, match="mine"):
        Broken(x).diff(x)


def test_the_derivative_can_be_compiled():
    value = RealAbs(0.5 - 0.5 * s.sqrt(1 - 4 * x)).diff(x)
    # The argument is 0.1127 > 0 at 0.1, where its derivative is 1/sqrt(0.6).
    assert abs(s.lambdify(x, value, "math")(0.1) - 0.6**-0.5) < 1e-12
