"""core.random.test_derivative_numerically and Derivative.doit_numerically:
values, protocols and random-stream continuation, against SymPy."""

import importlib
import inspect

import mpmath
import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_registered_signatures():
    for lib in (sympy, sympy_bela):
        module = importlib.import_module(f"{lib.__name__}.core.random")
        assert (
            str(inspect.signature(module.test_derivative_numerically))
            == "(f, z, tol=1e-06, a=2, b=-1, c=3, d=1)"
        )


@pytest.mark.parametrize("precision", [53, 90])
def test_values_and_stream_continuation(precision):
    old = mpmath.mp.prec
    try:
        mpmath.mp.prec = precision
        values = []
        for lib in (sympy, sympy_bela):
            random = importlib.import_module(f"{lib.__name__}.core.random")
            x = lib.Symbol("x")
            random.seed(19)
            result = random.test_derivative_numerically(lib.sin(x), x)
            derivative = lib.Derivative(lib.sin(x), x).doit_numerically(1 + lib.I)
            values.append((result, str(derivative), random.rng.getstate()))
            assert mpmath.mp.prec == precision
        assert values[0] == values[1]
    finally:
        mpmath.mp.prec = old


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_precision_restored_on_callback_error(lib):
    error = RuntimeError("substitution failed")
    x = lib.Symbol("x")
    precision = mpmath.mp.prec

    class Expression:
        def subs(self, *args):
            raise error

    class Receiver:
        free_symbols = frozenset({x})
        variables = (x,)
        expr = Expression()

    with pytest.raises(RuntimeError) as caught:
        lib.Derivative.doit_numerically(Receiver(), lib.Integer(1))
    assert caught.value is error
    assert mpmath.mp.prec == precision


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_strict_point_conversion(lib):
    x = lib.Symbol("x")
    derivative = lib.Derivative(lib.sin(x), x)
    assert derivative.doit_numerically("1") is NotImplementedError
    with pytest.raises(ValueError, match="cannot convert to mpmath number"):
        derivative.doit_numerically(x)
