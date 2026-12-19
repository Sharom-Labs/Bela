"""Pattern ownership and slot adjacency preserve different programs."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.parsing.mathematica import (
    MathematicaParser,
    parse_mathematica,
    parse_mathematica_to_fullformlist,
)


def test_mathematica_blank_needs_a_symbol():
    # ``x_``/``x_h`` build a Pattern only after a symbol.  After anything else
    # the blank stands on its own and merely multiplies: Mathematica reads
    # ``f[b]_c`` as ``Times[f[b], Blank[c]]``.
    chain = parse_mathematica_to_fullformlist
    assert chain("a_b") == ["Pattern", "a", ["Blank", "b"]]
    assert chain("x_Integer") == ["Pattern", "x", ["Blank", "Integer"]]
    assert chain("a_") == ["Pattern", "a", ["Blank"]]
    assert chain("f[b]_c") == ["Times", ["f", "b"], ["Blank", "c"]]
    assert chain("f[b]_") == ["Times", ["f", "b"], ["Blank"]]
    assert chain("f[b]__") == ["Times", ["f", "b"], ["BlankSequence"]]
    assert chain("f[b]___") == ["Times", ["f", "b"], ["BlankNullSequence"]]
    assert chain("f[b]_.") == ["Times", ["f", "b"], ["Optional", ["Blank"]]]
    assert chain("a'_") == ["Times", [["Derivative", "1"], "a"], ["Blank"]]
    assert chain("a____") == [
        "Times",
        ["Pattern", "a", ["BlankNullSequence"]],
        ["Blank"],
    ]
    assert chain("_?NumberQ") == ["PatternTest", ["Blank"], "NumberQ"]
    assert chain("f[x_?NumberQ]") == [
        "f",
        ["PatternTest", ["Pattern", "x", ["Blank"]], "NumberQ"],
    ]


def test_mathematica_blanks_and_patterns():
    # Anonymous blanks: with no symbol on the left there is nothing to name, so
    # the blank stands on its own -- ``f[_]``, ``f[_Integer]``, ``__Integer``.
    chain = parse_mathematica_to_fullformlist
    assert chain("_") == ["Blank"]
    assert chain("__") == ["BlankSequence"]
    assert chain("___") == ["BlankNullSequence"]
    assert chain("_.") == ["Optional", ["Blank"]]
    assert chain("f[_]") == ["f", ["Blank"]]
    assert chain("f[__]") == ["f", ["BlankSequence"]]
    assert chain("f[___]") == ["f", ["BlankNullSequence"]]
    assert chain("FalseQ[_]") == ["FalseQ", ["Blank"]]
    # ... and the head-restricted forms, named or not
    assert chain("_Integer") == ["Blank", "Integer"]
    assert chain("__Integer") == ["BlankSequence", "Integer"]
    assert chain("___Integer") == ["BlankNullSequence", "Integer"]
    assert chain("IntegersQ[__Integer]") == ["IntegersQ", ["BlankSequence", "Integer"]]
    assert chain("x_Integer") == ["Pattern", "x", ["Blank", "Integer"]]
    assert chain("x__Integer") == ["Pattern", "x", ["BlankSequence", "Integer"]]
    assert chain("x___Integer") == ["Pattern", "x", ["BlankNullSequence", "Integer"]]
    assert chain("_?NumberQ") == ["PatternTest", ["Blank"], "NumberQ"]
    assert chain("_Integer?Positive") == [
        "PatternTest",
        ["Blank", "Integer"],
        "Positive",
    ]

    # ``p : v`` names a pattern after a symbol and supplies a default otherwise.
    assert chain("a:b") == ["Pattern", "a", "b"]
    assert chain("s:{__}") == ["Pattern", "s", ["List", ["BlankSequence"]]]
    assert chain("x_:1") == ["Optional", ["Pattern", "x", ["Blank"]], "1"]
    assert chain("_:1") == ["Optional", ["Blank"], "1"]
    assert chain("__:b") == ["Optional", ["BlankSequence"], "b"]
    assert chain("a:b:c") == ["Optional", ["Pattern", "a", "b"], "c"]  # left assoc
    assert chain("a:b+c") == ["Pattern", "a", ["Plus", "b", "c"]]
    assert chain("a:b->c") == ["Rule", ["Pattern", "a", "b"], "c"]
    assert chain("f[s:{__}]") == ["f", ["Pattern", "s", ["List", ["BlankSequence"]]]]
    assert chain("s:{__}:>s") == [
        "RuleDelayed",
        ["Pattern", "s", ["List", ["BlankSequence"]]],
        "s",
    ]

    # A bracketing prefix must be completed before a tighter operator consumes it
    assert chain("(a+b)?c") == ["PatternTest", ["Plus", "a", "b"], "c"]
    assert chain("{a,b}?c") == ["PatternTest", ["List", "a", "b"], "c"]


def test_mathematica_whitespace_sensitive_tokens():
    # Blanks and slots bind to a neighbour only without a space between them.
    chain = parse_mathematica_to_fullformlist
    assert chain("a_b") == ["Pattern", "a", ["Blank", "b"]]
    assert chain("a _ b") == ["Times", "a", ["Blank"], "b"]
    assert chain("a__b") == ["Pattern", "a", ["BlankSequence", "b"]]
    assert chain("a __ b") == ["Times", "a", ["BlankSequence"], "b"]
    assert chain("a! _ b") == ["Times", ["Factorial", "a"], ["Blank"], "b"]
    assert chain("a + _") == ["Plus", "a", ["Blank"]]
    assert chain("#a") == ["Slot", ["_Str", "a"]]
    assert chain("# a") == ["Times", ["Slot", "1"], "a"]
    assert chain("#1") == ["Slot", "1"]
    assert chain("# f[x]") == ["Times", ["Slot", "1"], ["f", "x"]]


@pytest.mark.parametrize(
    "marker, head",
    [("_", "Blank"), ("__", "BlankSequence"), ("___", "BlankNullSequence")],
)
def test_pattern_ownership_and_two_sided_adjacency_matrix(marker, head):
    tree = parse_mathematica_to_fullformlist
    cases = [
        (f"x{marker}Integer", ["Pattern", "x", [head, "Integer"]]),
        (f"x{marker} Integer", ["Times", ["Pattern", "x", [head]], "Integer"]),
        (f"x {marker}Integer", ["Times", "x", [head, "Integer"]]),
        (f"x {marker} Integer", ["Times", "x", [head], "Integer"]),
        (f"f[x]{marker}Integer", ["Times", ["f", "x"], [head, "Integer"]]),
        (f"2{marker}Integer", ["Times", "2", [head, "Integer"]]),
    ]
    for source, expected in cases:
        assert tree(source) == expected
    assert tree(marker) == [head]


@pytest.mark.parametrize("gap", [" ", "\t", "  "])
def test_slots_and_blanks_keep_whitespace_meaning(gap):
    tree = parse_mathematica_to_fullformlist
    parser = MathematicaParser()
    assert tree("#name") == ["Slot", ["_Str", "name"]]
    assert tree("#" + gap + "name") == ["Times", ["Slot", "1"], "name"]
    assert tree("##name") == ["Times", ["SlotSequence", "1"], "name"]
    assert parser._from_mathematica_to_tokens("x" + gap + "_" + gap + "f") == [
        "x",
        "*",
        "_",
        "*",
        "f",
    ]
    assert parser._from_mathematica_to_tokens("#" + gap + "name") == ["#", "*", "name"]


@pytest.mark.parametrize(
    "arguments, expected", [("2,3", 25), ("-2,3", 1), ("0,0", 0), ("7,-3", 16)]
)
def test_numeric_slot_polynomial_value_certificates(arguments, expected):
    # Independent (a+b)^2 identity; never obtain a WANT from either parser.
    assert parse_mathematica("(#1^2+2 #1 #2+#2^2)&[" + arguments + "]") == expected


def test_exact_rational_slots_and_formal_names_remain_distinct():
    assert parse_mathematica("(#1^2+2 #1 #2+#2^2)&[1/2,1/3]") == s.Rational(25, 36)
    slot, seq, string = map(s.Function, ["Slot", "SlotSequence", "_Str"])
    name = s.Symbol("name")
    assert parse_mathematica("#name") == slot(string(name))
    assert parse_mathematica("# name") == slot(1) * name
    assert parse_mathematica("##name") == seq(1) * name
    assert parse_mathematica("_") == s.Function("Blank")()
