"""Sage's lazy converter protocol, exercised without installing Sage."""

import sys
from types import ModuleType

import pytest
import sympy_bela.sympy as sp


@pytest.mark.parametrize("kind", ["add", "matrix"])
def test_sage_hook_loads_converter_on_first_use(monkeypatch, kind):
    if kind == "add":
        value, base = sp.Symbol("x") + 1, sp.Basic
    else:
        value, base = sp.Matrix([[1]]), sp.MatrixBase

    interface = ModuleType("sage.interfaces.sympy")
    monkeypatch.setitem(sys.modules, "sage.interfaces.sympy", interface)
    interface.sympy_init = lambda: None
    with pytest.raises(
        NotImplementedError, match="conversion to SageMath is not implemented"
    ):
        value._sage_()

    converted = object()

    def initialize():
        monkeypatch.setattr(
            base, "_sage_", lambda obj: converted if obj is value else None
        )

    interface.sympy_init = initialize
    assert value._sage_() is converted


def test_undefined_function_converts_by_itself(monkeypatch):
    sage = ModuleType("sage")
    sage.all = ModuleType("sage.all")
    sage.all.function = lambda name: lambda *args: (name, args)
    monkeypatch.setitem(sys.modules, "sage", sage)
    monkeypatch.setitem(sys.modules, "sage.all", sage.all)
    f, g = sp.symbols("f g", cls=sp.Function)
    assert f._sage_()() == ("f", ())
    assert f(g())._sage_() == ("f", (("g", ()),))
