"""Source-compatible default evaluation and ordinary child dispatch."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_shared_descriptor():
    assert str(inspect.signature(sympy_bela.Basic.doit)) == str(
        inspect.signature(sympy.Basic.doit)
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_default_integral_evaluation(lib):
    x = lib.Symbol("x")
    expr = 2 * lib.Integral(x, x)
    assert expr.doit() == x**2
    assert expr.doit(deep=False) == expr
    assert expr.doit(integrals=False) == expr
    assert lib.Tuple(lib.Integral(x, x), x).doit() == lib.Tuple(x**2 / 2, x)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
@pytest.mark.parametrize("hints", [{}, {"deep": True}, {"custom": object()}])
def test_child_receives_exact_hints(lib, hints):
    seen = []
    marker = object()

    class Child(lib.Basic):
        def doit(self, **kwargs):
            seen.append(kwargs)
            return marker

    class Parent(lib.Basic):
        @property
        def func(self):
            return lambda *args: args

    assert Parent(Child()).doit(**hints) == (marker,)
    assert seen == [hints]
    if "custom" in hints:
        assert seen[0]["custom"] is hints["custom"]


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_callback_exception_identity(lib):
    error = RuntimeError("child failed")

    class Child(lib.Basic):
        def doit(self, **hints):
            raise error

    with pytest.raises(RuntimeError) as caught:
        lib.Basic(Child()).doit()
    assert caught.value is error


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_explicit_base_does_not_evaluate_the_receiver(lib):
    x = lib.Symbol("x")
    expr = lib.Integral(x, x)
    assert lib.Basic.doit(expr) == expr
    assert expr.doit() == x**2 / 2
