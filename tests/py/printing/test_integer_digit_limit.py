"""Native number printers obey the interpreter's decimal digit limit."""

import sys

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("limit", [640, 4300, 0])
@pytest.mark.parametrize("digits", [639, 640, 641, 4301])
@pytest.mark.parametrize("negative", [False, True])
@pytest.mark.parametrize("printer", ["str", "srepr", "latex", "pretty"])
def test_integer_digit_limit(limit, digits, negative, printer):
    def run(module):
        value = module.Integer(10) ** (digits - 1)
        if negative:
            value = -value
        function = str if printer == "str" else getattr(module, printer)
        try:
            return function(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    previous = sys.get_int_max_str_digits()
    try:
        sys.set_int_max_str_digits(limit)
        assert run(sympy_bela) == run(sympy)
    finally:
        sys.set_int_max_str_digits(previous)


def test_custom_printer_can_avoid_integer_conversion():
    def run(module):
        from importlib import import_module

        Base = import_module(module.__name__ + ".printing.str").StrPrinter

        class Custom(Base):
            def _print_Integer(self, expr):
                return "hidden"

        return Custom().doprint(module.Integer(10) ** 5000)

    assert run(sympy_bela) == run(sympy) == "hidden"
