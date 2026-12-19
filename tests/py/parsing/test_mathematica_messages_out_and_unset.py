"""Message tags, output references and unset must not lose source meaning."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.parsing.mathematica import (
    MathematicaParser,
    parse_mathematica,
    parse_mathematica_to_fullformlist,
)


def test_mathematica_message_name():
    chain = parse_mathematica_to_fullformlist
    assert chain("Foo::usage") == ["MessageName", "Foo", ["_Str", "usage"]]
    assert chain("Foo::usage::extra") == [
        "MessageName",
        "Foo",
        ["_Str", "usage"],
        ["_Str", "extra"],
    ]
    # binds tighter than everything else
    assert chain("a::b+c") == ["Plus", ["MessageName", "a", ["_Str", "b"]], "c"]
    assert chain("a::b[c]") == [["MessageName", "a", ["_Str", "b"]], "c"]
    assert chain('a::usage = "text"') == [
        "Set",
        ["MessageName", "a", ["_Str", "usage"]],
        ["_Str", "text"],
    ]


@pytest.mark.parametrize(
    "source, expected",
    [
        ("%0003", ["Out", "0003"]),
        ("f[%,%%,%3]", ["f", ["Out"], ["Out", "-2"], ["Out", "3"]]),
        ("2+%", ["Plus", "2", ["Out"]]),
        ("%%5", ["Times", ["Out", "-2"], "5"]),
        ("% 5", ["Times", ["Out"], "5"]),
        ("%x", ["Times", ["Out"], "x"]),
        ("x=.05", ["Set", "x", ".05"]),
        ("x=0.5", ["Set", "x", "0.5"]),
        ("x=. 5", ["Times", ["Unset", "x"], "5"]),
        ("x=.;y=.", ["CompoundExpression", ["Unset", "x"], ["Unset", "y"]]),
        ('s::"usage"', ["MessageName", "s", ["_Str", "usage"]]),
        ("s::α", ["MessageName", "s", ["_Str", "α"]]),
        ('"s::tag % =."', ["_Str", "s::tag % =."]),
        ("x (* % :: =. *) + y", ["Plus", "x", "y"]),
    ],
)
def test_exact_syntax_and_lexical_boundaries(source, expected):
    assert parse_mathematica_to_fullformlist(source) == expected


def test_output_run_lengths_and_token_nodes_have_independent_count_certificates():
    parser = MathematicaParser()
    for count in range(1, 65):
        expected = ["Out"] if count == 1 else ["Out", str(-count)]
        assert parser._from_mathematica_to_tokens("%" * count) == [expected]
        assert parse_mathematica_to_fullformlist("%" * count) == expected
    assert parser._from_mathematica_to_tokens("% %") == [["Out"], ["Out"]]
    assert parser._from_mathematica_to_tokens("x=.5") == ["x", "=", ".5"]
    assert parser._from_mathematica_to_tokens("x=.") == ["x", "=."]


def test_backend_keeps_formal_history_and_assignment_without_side_effects():
    x = s.Symbol("x")
    out, unset, set_ = map(s.Function, ["Out", "Unset", "Set"])
    assert parse_mathematica("%") == out()
    assert parse_mathematica("%%") == out(-2)
    assert parse_mathematica("%3") == out(3)
    assert parse_mathematica("x=.") == unset(x)
    assert parse_mathematica("x=.5") == set_(x, s.Float(".5"))
    assert parse_mathematica("x") == x
    assert parse_mathematica("s::usage") == s.Function("MessageName")(
        s.Symbol("s"), s.Function("_Str")(s.Symbol("usage"))
    )


def test_unset_lookahead_is_checked_for_every_ascii_digit():
    for digit in "0123456789":
        assert parse_mathematica_to_fullformlist("x=." + digit) == [
            "Set",
            "x",
            "." + digit,
        ]
        assert parse_mathematica_to_fullformlist("x=. " + digit) == [
            "Times",
            ["Unset", "x"],
            digit,
        ]
