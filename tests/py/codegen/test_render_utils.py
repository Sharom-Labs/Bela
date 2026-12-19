"""The render helpers of sympy.codegen (cutils.render_as_source_file,
futils.render_as_module, pyutils.render_as_module) against SymPy: custom
printers, settings and input errors."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def module(lib, name):
    return importlib.import_module(f"{lib.__name__}.codegen.{name}")


def test_custom_printer_keeps_settings_content_and_header_order():
    def outcome(lib):
        events = []
        content, settings = object(), {"custom": object()}

        class Printer:
            def __init__(self, actual):
                events.append(("settings", actual is settings))
                self.headers = ["z.h", "a.h"]

            def doprint(self, actual):
                events.append(("content", actual is content))
                return "code"

        text = module(lib, "cutils").render_as_source_file(
            content, Printer=Printer, settings=settings
        )
        return text, events

    assert outcome(sympy_bela) == outcome(sympy)


def test_falsey_settings_are_replaced():
    class Printer:
        def __init__(self, settings):
            assert type(settings) is dict and settings == {}
            self.headers = ()

        def doprint(self, content):
            return "code"

    render = module(sympy_bela, "cutils").render_as_source_file
    assert render(object(), Printer=Printer, settings=[]) == "\n\ncode"


def test_fortran_module_rejects_an_existing_module():
    messages = []
    for lib in (sympy, sympy_bela):
        existing = module(lib, "fnodes").Module("existing", [], [])
        with pytest.raises(ValueError) as error:
            module(lib, "futils").render_as_module(existing, "nested")
        messages.append(str(error.value))
    assert messages[0] == messages[1]


@pytest.mark.parametrize("content,standard", [(None, "python3"), (1, True)])
def test_python_module_raises_the_printer_type_error(content, standard):
    from sympy_bela.sympy.codegen.pyutils import PythonCodePrinter, render_as_module

    with pytest.raises(TypeError) as dependency:
        PythonCodePrinter({"standard": standard}).doprint(content)
    with pytest.raises(TypeError) as public_error:
        render_as_module(content, standard)
    assert str(public_error.value) == str(dependency.value)
