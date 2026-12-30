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
    # Bela's own converter needs SageMath itself.
    monkeypatch.setitem(sys.modules, "sympy_bela.sage", None)
    with pytest.raises(NotImplementedError, match="only inside SageMath"):
        value._sage_()

    own = ModuleType("sympy_bela.sage")
    own.to_sage = lambda obj: ("converted by Bela", obj)
    monkeypatch.setitem(sys.modules, "sympy_bela.sage", own)
    assert value._sage_() == ("converted by Bela", value)

    converted = object()

    def initialize():
        monkeypatch.setattr(
            base, "_sage_", lambda obj: converted if obj is value else None
        )

    interface.sympy_init = initialize
    assert value._sage_() is converted


def test_without_sage(monkeypatch):
    for name in ("sage", "sage.interfaces.sympy", "sympy_bela.sage"):
        monkeypatch.setitem(sys.modules, name, None)
    x = sp.Symbol("x")
    for convert in (x._sage_, lambda: x._symbolic_(list)):
        with pytest.raises(NotImplementedError, match="only inside SageMath"):
            convert()
    assert "_symbolic_" not in dir(x)


def test_classes_with_their_own_conversion():
    class Mine(sp.Basic):
        def _sage_(self):
            return 7

    assert Mine()._sage_() == 7
    assert Mine()._symbolic_(lambda value: ("ring", value)) == ("ring", 7)


def test_undefined_function_converts_by_itself(monkeypatch):
    sage = ModuleType("sage")
    sage.all = ModuleType("sage.all")
    sage.all.function = lambda name: lambda *args: (name, args)
    monkeypatch.setitem(sys.modules, "sage", sage)
    monkeypatch.setitem(sys.modules, "sage.all", sage.all)
    f, g = sp.symbols("f g", cls=sp.Function)
    assert f._sage_()() == ("f", ())
    assert f(g())._sage_() == ("f", (("g", ()),))
