"""Recursive calls retain ordinary source dispatch and object identity."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_shared_descriptor():
    assert str(inspect.signature(sympy_bela.Basic.rcall)) == str(
        inspect.signature(sympy.Basic.rcall)
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_atoms_and_lambda_tree(lib):
    x, y, z = lib.symbols("x y z")
    assert x.rcall(z) is x
    assert (x + lib.Lambda(y, 2 * y)).rcall(z) == x + 2 * z
    assert lib.Tuple(lib.Lambda(y, y + 1), x).rcall(2) == lib.Tuple(3, x)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_child_override(lib):
    seen = []

    class Child(lib.Basic):
        def rcall(self, *args):
            seen.append(args)
            return lib.Integer(7)

    x = lib.Symbol("x")
    assert lib.Basic(Child()).rcall(x).args == (lib.Integer(7),)
    assert seen == [(x,)]


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_callable_symbol_subclass(lib):
    class S(lib.Symbol):
        def __call__(self, *args):
            return args

    marker = object()
    assert S("x").rcall(marker) == (marker,)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_callable_return_and_exception_identity(lib):
    marker = object()

    class B(lib.Basic):
        def __call__(self, *args):
            return marker

    assert B().rcall(1) is marker
    error = RuntimeError("caller failure")

    class Failing(lib.Basic):
        def __call__(self, *args):
            raise error

    with pytest.raises(RuntimeError) as caught:
        Failing().rcall(1)
    assert caught.value is error


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_non_basic_child_error(lib):
    class B(lib.Basic):
        @property
        def args(self):
            return (1,)

    with pytest.raises(AttributeError, match="rcall"):
        B().rcall()


def _invalid_unbound(lib):
    try:
        lib.Basic.rcall(None, lib.Symbol("x"))
    except AttributeError as exc:
        return type(exc).__name__, str(exc)
    raise AssertionError("an unbound None receiver must fail at self.args")


def test_invalid_unbound_receiver():
    assert _invalid_unbound(sympy_bela) == _invalid_unbound(sympy)
