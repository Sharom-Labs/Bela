"""A method of a user's class can call the one it inherits by `super()`."""

import pytest
import sympy_bela.sympy as s

x, y = s.symbols("x y")
real = s.Symbol("real", real=True)


def test_derivatives_through_several_classes():
    class Twice(s.sin):
        def _eval_derivative(self, symbol):
            return 2 * s.sin._eval_derivative(self, symbol)

    class Again(Twice):
        def _eval_derivative(self, symbol):
            return 5 * super()._eval_derivative(symbol)

    class Partial(Twice):
        def fdiff(self, argindex=1):
            return 7 * super().fdiff(argindex)

    class Mixin:
        def _eval_derivative(self, symbol):
            return 3 * super()._eval_derivative(symbol)

    class Mixed(Mixin, s.Function):
        def fdiff(self, argindex=1):
            return s.tan(self.args[0])

    inner = 2 * x * s.cos(x**2)
    assert Twice(x**2).diff(x) == 2 * inner
    assert Again(x**2).diff(x) == 10 * inner
    assert Partial(x**2).diff(x) == 14 * inner
    assert Mixed(x**2).diff(x) == 6 * x * s.tan(x**2)


@pytest.mark.parametrize(
    "parent, args",
    [
        (s.Function, (x**2,)),
        (s.exp, (x**2,)),
        (s.Abs, (x,)),
        (s.besselj, (y, x**2)),
        (s.atan2, (y, x)),
        (s.Sum, (x**y, (y, 1, 3))),
        (s.Add, (x, x**2)),
        (s.Mul, (x, y, s.sin(x))),
        (s.Pow, (x, x * y)),
    ],
)
def test_the_inherited_derivative_is_that_of_a_class_without_the_method(parent, args):
    class Child(parent):
        def _eval_derivative(self, symbol):
            return super()._eval_derivative(symbol)

    class Plain(parent):
        pass

    def derivative(cls):
        value = cls(*args).diff(x)
        return value.replace(lambda e: type(e) is cls, lambda e: s.Tuple(*e.args))

    assert derivative(Child) == derivative(Plain)


def test_an_atomic_expression():
    class Atomic(s.core.expr.AtomicExpr):
        def _eval_derivative(self, symbol):
            return s.Integer(4) if symbol == x else super()._eval_derivative(symbol)

    e = Atomic()
    assert e._eval_derivative(x) == 4
    assert e._eval_derivative(y) == 0
    assert e._eval_derivative(e) == 1


@pytest.mark.parametrize("parent", [s.Function, s.sin, s.exp, s.gamma])
def test_a_numerical_value(parent):
    class Held(parent):
        def _eval_evalf(self, prec):
            return super()._eval_evalf(prec)

    e = Held(s.sqrt(2))
    assert e.evalf() == e
    assert (e + s.sqrt(3)).evalf().has(Held)


def test_a_numerical_value_by_an_implementation():
    class Implemented(s.Function):
        _imp_ = staticmethod(lambda value: value + 0.5)

        def _eval_evalf(self, prec):
            return 2 * super()._eval_evalf(prec)

    assert Implemented(2).evalf() == 5.0


def test_automatic_evaluation_keeps_the_class():
    class Odd(s.sin):
        @classmethod
        def eval(cls, argument):
            return super().eval(argument)

        def fdiff(self, argindex=1):
            return 9 * s.cos(self.args[0])

    assert Odd(0) == 0
    assert Odd(-x) == -Odd(x)
    assert Odd(-x).diff(x) == -9 * s.cos(x)


def test_facts():
    class Known(s.exp):
        def _eval_is_extended_real(self):
            return super()._eval_is_extended_real()

        def _eval_is_zero(self):
            return super()._eval_is_zero()

        def _eval_is_finite(self):
            return super()._eval_is_finite()

    assert Known(real).is_real is True
    assert Known(real).is_finite is True
    assert Known(x).is_extended_real is None
    assert Known(x).is_zero is False
