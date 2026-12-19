"""ASCII Mathematica symbol names must survive lexical analysis intact."""

import itertools

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.parsing.mathematica import MathematicaParser, parse_mathematica

NAMES = [
    "$Version",
    "x$1",
    "x$2",
    "Other`sym",
    "Other`x",
    "a`b",
    "$",
    "$x",
    "x$",
    "a``b",
    "Other`$x",
    "$a`b$2",
]


@pytest.mark.parametrize("name", NAMES)
def test_symbol_identity_is_not_lost(name):
    assert parse_mathematica(name) == sympy_bela.Symbol(name)
    assert MathematicaParser()._from_mathematica_to_tokens(name) == [name]
    assert MathematicaParser()._is_op(name) is False


@pytest.mark.parametrize("name", ["$f", "f$1", "Other`f", "Other`$f"])
def test_function_identity_is_not_lost(name):
    x = sympy_bela.Symbol("x")
    assert parse_mathematica(f"{name}[x]") == sympy_bela.Function(name)(x)


def test_distinct_names_have_independent_exact_value_certificate():
    x = sympy_bela.Symbol("x")
    dollar = sympy_bela.Symbol("$x")
    numbered = sympy_bela.Symbol("x$2")
    context = sympy_bela.Symbol("Other`x")
    values = {x: 7, dollar: 12, numbered: 13, context: 17}
    for source, expected in [("$x + x", 19), ("x$2 + x", 20), ("Other`x - x", 10)]:
        expression = parse_mathematica(source)
        assert expression.subs(values) == expected


def test_ascii_identifier_grammar_token_certificate():
    parser = MathematicaParser()
    # First characters cannot be digits, underscores or context separators.
    # Each continuation class is exercised alone and in every three-way pair.
    for start, tail in itertools.product("aZ$", itertools.product("aZ09$`", repeat=3)):
        name = start + "".join(tail)
        assert parser._from_mathematica_to_tokens(name) == [name]
    assert parser._from_mathematica_to_tokens("x_h") == ["x", "_", "h"]
    assert parser._from_mathematica_to_tokens("x__h") == ["x", "__", "h"]


def test_string_and_comment_boundaries_are_unchanged():
    parser = MathematicaParser()
    assert parser._from_mathematica_to_tokens('"$Version Other`x"') == [
        ["_Str", "$Version Other`x"]
    ]
    assert parser._from_mathematica_to_tokens("Other`x (* $ignored *) + $y") == [
        "Other`x",
        "+",
        "$y",
    ]


def test_fallback_conversion_reuses_native_symbol_rules():
    parser = MathematicaParser()
    x = sympy_bela.Symbol("$x")
    assert parser._from_fullformlist_to_sympy(["Simplify", "$x"]) == x
    assert parse_mathematica("Expand[($x + 1)^2]") == x**2 + 2 * x + 1


@pytest.mark.parametrize("context", ["System", "Global"])
def test_default_context_aliases_do_not_create_distinct_symbols(context):
    parser = MathematicaParser()
    x = sympy_bela.Symbol("x")
    assert parser._from_mathematica_to_tokens(f"{context}`x") == ["x"]
    assert parse_mathematica(f"{context}`x") == x
    assert parse_mathematica(f"{context}`x - x") == 0
    assert parse_mathematica(f"{context}`$x") == sympy_bela.Symbol("$x")
    assert parse_mathematica(f"{context}`Other`x") == sympy_bela.Symbol("Other`x")
    assert parse_mathematica(f"{context}`f[x]") == sympy_bela.Function("f")(x)
    assert parse_mathematica(f"{context}`") == sympy_bela.Symbol(f"{context}`")


def test_default_context_builtin_dispatch_is_preserved():
    x = sympy_bela.Symbol("x")
    assert parse_mathematica("System`Pi") == sympy_bela.pi
    assert parse_mathematica("System`Sin[x]") == sympy_bela.sin(x)
    assert parse_mathematica("Other`Pi") == sympy_bela.Symbol("Other`Pi")
    assert parse_mathematica("$I") == sympy_bela.Symbol("$I")
    assert MathematicaParser()._from_mathematica_to_tokens('"Global`x"') == [
        ["_Str", "Global`x"]
    ]
