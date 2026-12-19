"""The shared default key preserves source structure and callback protocols."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "expression",
    [
        "None",
        "True",
        "False",
        "2",
        "-3",
        "2.5",
        "'x'",
        "'x + 1'",
        "x",
        "x + 1",
        "sin(x)",
        "x**2",
        "Tuple(x, 1)",
        "[]",
        "()",
        "[2, 1]",
        "('b', 'a')",
        "{'b': 2, 'a': 1}",
        "{2, 1}",
        "[x, ['z', Rational(1, 2)]]",
        "Function('f')",
    ],
)
def test_source_keys(expression):
    keys = []
    for lib in (sympy, sympy_bela):
        item = eval(expression, vars(lib) | {"x": lib.Symbol("x")})
        keys.append(str(lib.default_sort_key(item)))
    assert keys[0] == keys[1]


def test_table_signature():
    assert str(inspect.signature(sympy_bela.default_sort_key)) == str(
        inspect.signature(sympy.default_sort_key)
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_keyword_override_and_return_identity(lib):
    calls = []
    result = []

    class B(lib.Basic):
        def sort_key(self, *, order=None):
            calls.append(order)
            return result

    assert lib.default_sort_key(B(), order="lex") is result
    assert calls == ["lex"]


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_strict_sympify_protocol(lib):
    class Convertible:
        def _sympy_(self):
            return lib.Symbol("x")

    assert lib.default_sort_key(Convertible()) == lib.default_sort_key(lib.Symbol("x"))

    class Failing:
        def _sympy_(self):
            raise ValueError("conversion failed")

    with pytest.raises(ValueError, match="conversion failed"):
        lib.default_sort_key(Failing())


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_foreign_fallback(lib):
    class Foreign:
        def __str__(self):
            return "retained text"

    result = lib.default_sort_key(Foreign())
    assert result[0] == (0, 0, "Foreign")
    assert result[1] == (1, ("retained text",))


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_nested_order_keyword(lib):
    calls = []

    class B(lib.Basic):
        def sort_key(self, *, order=None):
            calls.append(order)
            return (1,)

    result = lib.default_sort_key([B(), B()], order="lex")
    assert result[1] == (2, ((1,), (1,)))
    assert calls == ["lex", "lex"]


@pytest.mark.parametrize(
    "value", ["0", "Rational(2,3)", "Float('0.1')", "oo", "nan", "pi", "x"]
)
def test_number_sort_key_method(value):
    assert str(sympy_bela.Number.sort_key(sympy_bela.sympify(value))) == str(
        sympy.Number.sort_key(sympy.sympify(value))
    )
