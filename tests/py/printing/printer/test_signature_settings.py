"""Printer signatures track mutable settings without rebuilding unchanged defaults."""

import inspect
from typing import ClassVar

from sympy_bela.sympy.printing.printer import Printer, print_function


def test_signature_settings_remain_live(monkeypatch):
    class CustomPrinter(Printer):
        _default_settings: ClassVar = {"unit": "i", "names": {}}
        _global_settings: ClassVar = {}

    @print_function(CustomPrinter)
    def render(expr, **settings):
        return expr

    first = inspect.signature(render)
    assert first.parameters["unit"].default == "i"
    names = first.parameters["names"].default
    CustomPrinter._default_settings["names"]["x"] = "y"
    assert inspect.signature(render).parameters["names"].default is names
    assert names == {"x": "y"}

    CustomPrinter.set_global_settings(unit="j")
    assert inspect.signature(render).parameters["unit"].default == "j"
    assert first.parameters["unit"].default == "i"
    del CustomPrinter._global_settings["unit"]
    assert inspect.signature(render).parameters["unit"].default == "i"

    # Equality alone is insufficient: False and 0 must remain distinct defaults.
    CustomPrinter._default_settings["unit"] = False
    assert inspect.signature(render).parameters["unit"].default is False
    CustomPrinter._default_settings["unit"] = 0
    assert inspect.signature(render).parameters["unit"].default is not False
    assert inspect.signature(render).parameters["unit"].default == 0

    CustomPrinter._default_settings["extra"] = None
    assert inspect.signature(render).parameters["extra"].default is None
    del CustomPrinter._default_settings["extra"]
    assert "extra" not in inspect.signature(render).parameters

    monkeypatch.setitem(render.__wrapped__.__annotations__, "return", str)
    assert inspect.signature(render).return_annotation is str
