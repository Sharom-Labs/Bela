"""Named escapes and constants are interpreted by the shared native parser."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.parsing.mathematica import (
    MathematicaParser,
    named_characters_to_unicode,
    parse_mathematica,
    parse_mathematica_to_fullformlist,
)


@pytest.mark.parametrize(
    "name, value", [("ExponentialE", s.E), ("ImaginaryI", s.I), ("ImaginaryJ", s.I)]
)
def test_constant_aliases_are_exact_atoms(name, value):
    parser = MathematicaParser()
    assert parse_mathematica(name) is value
    assert parser._from_fullformlist_to_sympy(name) is value
    assert parse_mathematica("System`" + name) is value
    assert parse_mathematica("Global`" + name) is value
    assert parse_mathematica("Other`" + name) == s.Symbol("Other`" + name)
    assert parse_mathematica(name + "2") == s.Symbol(name + "2")
    assert parse_mathematica(name + "[x]") == s.Function(name)(s.Symbol("x"))


def test_constant_alias_arithmetic_certificates():
    assert parse_mathematica("Log[ExponentialE^2]") == 2
    assert parse_mathematica("ImaginaryI^2 + ImaginaryJ^2") == -2


@pytest.mark.parametrize(
    "name, expected",
    [
        ("Alpha", "α"),
        ("Beta", "β"),
        ("CapitalGamma", "Γ"),
        ("LongEqual", "=="),
        ("ImaginaryI", "ImaginaryI"),
    ],
)
def test_named_character_conversion_and_adjacency(name, expected):
    source = "x\\[" + name + "]y"
    assert named_characters_to_unicode(source) == "x" + expected + "y"


def test_named_identifier_and_relation_certificates():
    assert parse_mathematica(r"x\[Beta]y") == s.Symbol("xβy")
    x, beta, y = map(s.Symbol, ["x", "β", "y"])
    expression = parse_mathematica(r"x \[Beta] y")
    assert expression == x * beta * y
    assert expression.subs({x: 2, beta: 3, y: 5}) == 30
    assert parse_mathematica(r"a\[LongEqual]b") == s.Eq(s.Symbol("a"), s.Symbol("b"))
    assert parse_mathematica(r"Sin[\[Alpha]]") == s.sin(s.Symbol("α"))
    assert parse_mathematica_to_fullformlist(r"x\[Beta]y") == "xβy"
    assert parse_mathematica_to_fullformlist(r"a\[LongEqual]b") == ["Equal", "a", "b"]


def test_preprocessing_is_before_string_and_comment_recognition():
    assert named_characters_to_unicode(r'"\[Alpha]" (* \[Beta] *)') == '"α" (* β *)'
    assert parse_mathematica_to_fullformlist(r'"\[Alpha]"') == ["_Str", "α"]
    assert parse_mathematica(r"x (* \[Beta] *) + y") == s.Symbol("x") + s.Symbol("y")
    # Low-level tokenization is intentionally not the source preprocessing API.
    assert MathematicaParser()._from_mathematica_to_tokens(r"\[Alpha]") != ["α"]


@pytest.mark.parametrize(
    "source, error, message",
    [
        (r"\[Unknown]", ValueError, "Unknown Mathematica named character: Unknown"),
        (r"\[Alpha", SyntaxError, r"Unmatched '\[' in '\[Alpha'"),
        (r"\[Alpha]\[bad1]", SyntaxError, "Unmatched '\\[' in 'α\\[bad1]'"),
        (
            r"\[ bad \[Unknown]",
            ValueError,
            "Unknown Mathematica named character: Unknown",
        ),
    ],
)
def test_exact_error_class_message_and_priority(source, error, message):
    for convert in [
        named_characters_to_unicode,
        parse_mathematica,
        parse_mathematica_to_fullformlist,
    ]:
        with pytest.raises(error) as caught:
            convert(source)
        assert str(caught.value) == message


def test_fullform_helper_has_no_evaluation_or_symbol_conversion():
    assert parse_mathematica_to_fullformlist("Sin[x]^2 Tan[y]") == [
        "Times",
        ["Power", ["Sin", "x"], "2"],
        ["Tan", "y"],
    ]
    assert parse_mathematica_to_fullformlist("ExponentialE") == "ExponentialE"
    assert MathematicaParser().parse_fullformlist("F[7,5,3]") == ["F", "7", "5", "3"]
