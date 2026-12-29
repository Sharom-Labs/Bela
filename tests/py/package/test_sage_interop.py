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


def test_undefined_function_uses_the_installed_helper(monkeypatch):
    """`f` is a class, so its conversion needs a helper for classes, and it
    may have been made before Sage put its own helper in place."""
    from sympy_bela.sympy.core import function

    f = sp.Function("f")
    x = sp.Symbol("x")

    class Helper:
        def __get__(self, instance, owner):
            return lambda: (owner.__name__, instance)

    monkeypatch.setattr(function, "_undef_sage_helper", Helper())
    # Sage also puts a plain method on the base class.
    monkeypatch.setattr(function.AppliedUndef, "_sage_", lambda self: None)
    assert f._sage_() == ("f", None)
    assert f(x)._sage_() == ("f", f(x))
    assert sp.Function("g")._sage_() == ("g", None)


def test_undefined_function_converts_by_itself(monkeypatch):
    sage = ModuleType("sage")
    sage.all = ModuleType("sage.all")
    sage.all.function = lambda name: lambda *args: (name, args)
    monkeypatch.setitem(sys.modules, "sage", sage)
    monkeypatch.setitem(sys.modules, "sage.all", sage.all)
    f, g = sp.symbols("f g", cls=sp.Function)
    assert f._sage_()() == ("f", ())
    assert f(g())._sage_() == ("f", (("g", ()),))


def test_domain_rationals_convert_to_sage_s_field(monkeypatch):
    def field(pair):
        return "QQ", pair

    value = sp.QQ(1, 2) - 2
    assert value._rational_(field) == ("QQ", (-3, 2))
    # Sage also calls it without naming the field.
    module = ModuleType("sage.rings.rational_field")
    module.QQ = field
    for name in ("sage", "sage.rings"):
        monkeypatch.setitem(sys.modules, name, ModuleType(name))
    monkeypatch.setitem(sys.modules, "sage.rings.rational_field", module)
    assert value._rational_() == ("QQ", (-3, 2))
