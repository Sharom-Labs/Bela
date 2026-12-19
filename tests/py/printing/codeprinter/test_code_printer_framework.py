"""The CodePrinter machinery shared by the code printers: indent_code,
constructor settings, the mutable function tables and doprint's argument
conversion, against SymPy's where SymPy defines the behaviour."""

import importlib
import inspect

import pytest

PRINTERS = [
    ("c", "C89CodePrinter"),
    ("glsl", "GLSLPrinter"),
    ("jscode", "JavascriptCodePrinter"),
    ("rcode", "RCodePrinter"),
    ("rust", "RustCodePrinter"),
    ("julia", "JuliaCodePrinter"),
    ("octave", "OctaveCodePrinter"),
    ("fortran", "FCodePrinter"),
]


@pytest.mark.parametrize("module,name", PRINTERS)
@pytest.mark.parametrize("source", ["", "x = 1;\n", ["x = 1;\n"], ("x = 1;\n",)])
def test_indent_native_and_sympy(module, name, source):
    cls = getattr(importlib.import_module(f"sympy_bela.printing.{module}"), name)
    reference = getattr(importlib.import_module(f"sympy.printing.{module}"), name)
    printer = cls()
    actual = printer.indent_code(source)
    assert actual == reference().indent_code(source)
    assert type(actual) is (str if isinstance(source, str) else list)
    assert str(inspect.signature(cls.indent_code)) == "(self, code)"


def test_settings_memo_observes_mutated_function_table():
    from sympy_bela.sympy import Function, Symbol
    from sympy_bela.sympy.printing.pycode import PythonCodePrinter

    printer = PythonCodePrinter({"user_functions": {"f": "first"}})
    expression = Function("f")(Symbol("x"))
    assert printer.doprint(expression) == "first(x)"
    printer.known_functions["f"] = "second"
    assert printer.doprint(expression) == "second(x)"


@pytest.mark.parametrize("fully_qualified", [True, False])
def test_module_format_registration_and_native_parity(fully_qualified):
    from sympy.printing.pycode import PythonCodePrinter as Reference
    from sympy_bela.sympy.printing.pycode import PythonCodePrinter

    settings = {"fully_qualified_modules": fully_qualified}
    printer = PythonCodePrinter(settings)
    reference = Reference(settings)
    fqn = "numpy.linalg.solve"
    assert printer._module_format(fqn) == reference._module_format(fqn)
    assert dict(printer.module_imports) == dict(reference.module_imports)


def test_constructor_consumes_only_special_c_settings():
    from sympy.printing.c import C89CodePrinter as Reference
    from sympy_bela.sympy.printing.c import C89CodePrinter

    given = {"math_macros": {}, "type_mappings": {}, "user_functions": {"f": "myf"}}
    reference_given = {
        "math_macros": {},
        "type_mappings": {},
        "user_functions": {"f": "myf"},
    }
    printer = C89CodePrinter(given)
    reference = Reference(reference_given)
    assert given == reference_given == {"user_functions": {"f": "myf"}}
    assert printer.known_functions["f"] == reference.known_functions["f"]
    assert printer.math_macros == reference.math_macros == {}


@pytest.mark.parametrize("standard", [66, 77, 90, 95, 2003, 2008])
def test_fortran_constructor_standard_parity(standard):
    from sympy.printing.fortran import FCodePrinter as Reference
    from sympy_bela.sympy.printing.fortran import FCodePrinter

    assert (
        FCodePrinter({"standard": standard})._settings["standard"]
        == Reference({"standard": standard})._settings["standard"]
    )


def test_doprint_dict_keys_are_strictly_converted():
    from sympy_bela.sympy.printing.pycode import PythonCodePrinter

    with pytest.raises(TypeError, match="cannot convert str to an sympy_bela expression"):
        PythonCodePrinter().doprint({"x": 1})


def test_sequence_conversion_order_and_first_failure():
    from sympy_bela.sympy.printing.c import C89CodePrinter

    class Lines:
        def __len__(self):
            raise ValueError("ignored by Vec extraction")

        def __getitem__(self, index):
            if index == 0:
                return "x = 1;"
            if index == 1:
                return object()
            raise AssertionError("must not fetch after a failed string extraction")

    with pytest.raises(TypeError):
        C89CodePrinter().indent_code(Lines())


def test_indent_rejects_nonsequence_without_consuming_it():
    from sympy_bela.sympy.printing.c import C89CodePrinter

    events = []

    def lines():
        events.append("iterated")
        yield "x = 1;"

    with pytest.raises(TypeError):
        C89CodePrinter().indent_code(lines())
    assert events == []
