"""``core.traversal``: preorder/postorder traversal (skip, iterator alias) and
``bottom_up`` callback errors, against SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def module(lib, suffix):
    return importlib.import_module(f"{lib.__name__}.{suffix}")


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_preorder_alias_skip_and_error_boundary(lib):
    x, y = lib.symbols("x y")
    expr = lib.Add(x, lib.Mul(x, y, evaluate=False), evaluate=False)
    iterator = lib.preorder_traversal(expr)
    alias = iter(iterator)
    assert alias is iterator
    assert next(alias) is expr
    iterator.skip()
    with pytest.raises(StopIteration):
        next(alias)
    assert list(lib.postorder_traversal(x + y))[-1] == x + y


def test_traversal_callback_exception_is_not_replaced():
    traversal = module(sympy_bela, "core.traversal")
    x, y = sympy_bela.symbols("x y")
    error = LookupError("co2 traversal")

    def callback(value):
        raise error

    with pytest.raises(LookupError) as caught:
        traversal.bottom_up(x + y, callback)
    assert caught.value is error
