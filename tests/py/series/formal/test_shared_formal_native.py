"""The canonical Coeff class and FPS receiver work through either adapter."""

from sympy_bela.sympy import Symbol, exp, fps
from sympy_bela.sympy.series.formal import Coeff


def test_coefficient_eval_and_unevaluated_class():
    x, k = Symbol("x"), Symbol("k")
    assert Coeff.eval(x**2, x, k) is None
    assert Coeff(x**2, x, k).func is Coeff
    assert Coeff(x**2, x, 2) == 1
    assert Coeff(x**2, x, 1) == 0


def test_default_and_custom_coefficient_classes():
    class CustomCoeff(Coeff):
        @classmethod
        def eval(cls, p, x, n):
            return 7

    x = Symbol("x")
    assert CustomCoeff(x**2, x, 2) == 7
    assert Coeff(x**2, x, 2) == 1
    assert fps(exp(x), x).truncate(3).removeO() == 1 + x + x**2 / 2
