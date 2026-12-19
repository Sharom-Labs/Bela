"""Callable invertibility helper in both supported callable forms."""

import importlib

import pytest
import sympy as sp
import sympy_bela.sympy as sr


def result(call):
    try:
        return ("ok", str(call()))
    except Exception as e:  # noqa: BLE001 -- exact reference exception parity
        return (type(e).__name__, str(e))


@pytest.mark.parametrize("text", ["2*x+1", "-3*x", "x**2", "x**3", "5", "sin(x)"])
@pytest.mark.parametrize("python_callable", [False, True])
def test_callable(text, python_callable):
    def run(lib):
        fn = importlib.import_module(
            f"{lib.__name__}.sets.sets"
        ).is_function_invertible_in_set
        x = lib.Symbol("x")
        e = lib.sympify(text)
        f = (lambda u: e.subs(x, u)) if python_callable else lib.Lambda(x, e)
        return result(lambda: fn(f, lib.S.Reals))

    assert run(sr) == run(sp)


@pytest.mark.parametrize("name", ["exp", "log", "sin", "cos"])
def test_builtin_class(name):
    def run(lib):
        fn = importlib.import_module(
            f"{lib.__name__}.sets.sets"
        ).is_function_invertible_in_set
        return result(lambda: fn(getattr(lib, name), lib.S.Reals))

    assert run(sr) == run(sp)


def test_comparison_protocol():
    class Equal:
        def __eq__(self, other):
            return True

    def run(lib):
        fn = importlib.import_module(
            f"{lib.__name__}.sets.sets"
        ).is_function_invertible_in_set
        return result(lambda: fn(Equal(), lib.S.Reals))

    assert run(sr) == run(sp)
