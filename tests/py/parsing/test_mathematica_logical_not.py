"""Prefix Not must not be consumed as a missing-operand factorial."""

import itertools

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.parsing.mathematica import (
    parse_mathematica,
    parse_mathematica_to_fullformlist,
)


@pytest.mark.parametrize(
    "source, expected",
    [
        ("x!!", ["Factorial2", "x"]),
        ("!x!", ["Not", ["Factorial", "x"]]),
        ("! !x", ["Not", ["Not", "x"]]),
    ],
)
def test_unmodified_source_has_correct_operator_heads(source, expected):
    assert parse_mathematica_to_fullformlist(source) == expected


def test_independent_boolean_truth_certificates():
    symbols = s.symbols("x1 x2 x3 x4")
    cases = [
        ("!x1", lambda a, b, c, d: not a),
        ("x1 && !x2", lambda a, b, c, d: a and not b),
        ("!x1 || !x2", lambda a, b, c, d: not a or not b),
        ("!(x1 && x2) || x3 && !x4", lambda a, b, c, d: not (a and b) or (c and not d)),
        ("! !x1", lambda a, b, c, d: a),
    ]
    for source, independent in cases:
        expression = parse_mathematica(source)
        for values in itertools.product([False, True], repeat=4):
            result = expression.subs(dict(zip(symbols, values, strict=True)))
            assert result == s.sympify(independent(*values)), (source, values)
    assert parse_mathematica("!True") is s.false
    assert parse_mathematica("!False") is s.true
    assert parse_mathematica("Not[True]") is s.false


def test_factorials_have_independent_exact_values():
    assert parse_mathematica("4!3!") == 144
    # Both pinned master and 1.14 leave Factorial2 as an undefined head.
    # Preserve that API boundary rather than silently adopting new domains.
    assert parse_mathematica("7!!") == s.Function("Factorial2")(7)
    assert parse_mathematica("!0!") is s.false
    assert parse_mathematica("!0") is s.true
    assert parse_mathematica("!3") is s.false
    x = s.Symbol("x")
    assert parse_mathematica("- -x") == x
    assert parse_mathematica("x!") == s.factorial(x)


def test_prefix_not_parses_to_not():
    assert parse_mathematica("!x") == s.Not(s.Symbol("x"))


@pytest.mark.parametrize(
    "source, tail",
    [
        ("- -x", ["Times", "-1", ["Times", "-1", "x"]]),
        ("! !x", ["Not", ["Not", "x"]]),
    ],
)
def test_reparse_preserves_earlier_statements_without_evaluation(source, tail):
    assert parse_mathematica_to_fullformlist("f[1]\n" + source) == [
        "CompoundExpression",
        ["f", "1"],
        tail,
    ]
    assert parse_mathematica_to_fullformlist("a\nb\n" + source) == [
        "CompoundExpression",
        "a",
        "b",
        tail,
    ]


def test_bounded_nested_reparse_and_reference_syntax_boundaries():
    source = "! " * 64 + "True"
    assert parse_mathematica(source) is s.true
    source = "- " * 64 + "x"
    assert parse_mathematica(source) == s.Symbol("x")
    assert parse_mathematica_to_fullformlist("f[1]\n" + source)[0:2] == [
        "CompoundExpression",
        ["f", "1"],
    ]
    # Empty source calls remain rejected by both reference versions, while
    # direct full-form conversion retains the Boolean identities.
    from sympy.parsing.mathematica import parse_mathematica as old_parse
    from sympy_bela.sympy.parsing.mathematica import MathematicaParser

    parser = MathematicaParser()
    for name, expected in [("And", s.true), ("Or", s.false)]:
        for convert in [parse_mathematica, old_parse]:
            with pytest.raises(SyntaxError, match="unable to create a single AST"):
                convert(name + "[]")
        assert parser._from_fullformlist_to_sympy([name]) is expected
