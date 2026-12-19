"""Formal operators must retain their own heads, order and precedence."""

import itertools

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.parsing.mathematica import parse_mathematica
from sympy_bela.sympy.parsing.mathematica import parse_mathematica_to_fullformlist as tree

INFIX = [
    ("∴", "Therefore", "Therefore"),
    ("↔", "LeftRightArrow", "LeftRightArrow"),
    ("≈", "TildeTilde", "TildeTilde"),
    ("⊕", "CirclePlus", "CirclePlus"),
    ("⋆", "Star", "Star"),
    ("⊗", "CircleTimes", "CircleTimes"),
]


@pytest.mark.parametrize("glyph, name, head", INFIX)
def test_literal_named_and_explicit_formal_heads_are_equivalent(glyph, name, head):
    expected = [head, "a", "b"]
    for source in [f"a{glyph}b", f"a \\[{name}] b", f"{head}[a,b]"]:
        assert tree(source) == expected
        assert parse_mathematica(source) == s.Function(head)(*s.symbols("a b"))
    chain = (
        [head, "a", [head, "b", "c"]] if head == "Therefore" else [head, "a", "b", "c"]
    )
    assert tree(f"a{glyph}b{glyph}c") == chain


def test_cross_level_precedence_matrix_has_independent_golden_trees():
    # Strict order, loose to tight, with ordinary arithmetic as anchors.
    levels = [
        ("∴", "Therefore"),
        ("↔", "LeftRightArrow"),
        ("≈", "TildeTilde"),
        ("+", "Plus"),
        ("⊕", "CirclePlus"),
        ("⋆", "Star"),
        ("*", "Times"),
        ("⊗", "CircleTimes"),
        ("^", "Power"),
    ]
    for (low, low_head), (high, high_head) in itertools.combinations(levels, 2):
        assert tree(f"a{low}b{high}c") == [low_head, "a", [high_head, "b", "c"]]
        assert tree(f"a{high}b{low}c") == [low_head, [high_head, "a", "b"], "c"]


@pytest.mark.parametrize(
    "glyph, name, head", [("∇", "Del", "Del"), ("□", "Square", "Square")]
)
def test_prefix_operators_preserve_function_identity_and_power_precedence(
    glyph, name, head
):
    x = s.Symbol("x")
    assert tree(glyph + "x^2") == [head, ["Power", "x", "2"]]
    assert tree(glyph + "(x+y)") == [head, ["Plus", "x", "y"]]
    assert tree(f"\\[{name}]x") == [head, "x"]
    assert parse_mathematica(glyph + "x") == s.Function(head)(x)


def test_matchfix_angle_brackets_preserve_every_argument_and_nesting():
    source = r"\[LeftAngleBracket]a,\[LeftAngleBracket]b,c\[RightAngleBracket]\[RightAngleBracket]"
    assert tree(source) == ["AngleBracket", "a", ["AngleBracket", "b", "c"]]
    assert tree("〈a+b,c*d〉") == [
        "AngleBracket",
        ["Plus", "a", "b"],
        ["Times", "c", "d"],
    ]
    assert parse_mathematica("〈a,b〉") == s.Function("AngleBracket")(*s.symbols("a b"))
    assert tree('"〈a⋆b〉"') == ["_Str", "〈a⋆b〉"]
    assert tree("x (* 〈 ⋆ 〉 *) + y") == ["Plus", "x", "y"]


@pytest.mark.parametrize("source", ["〈a]", "[a〉", "〈a}"])
def test_mismatched_angle_enclosures_fail_explicitly(source):
    with pytest.raises(SyntaxError, match="unmatched enclosure"):
        tree(source)


def test_formal_operators_do_not_inherit_times_or_boolean_semantics():
    a, b = s.symbols("a b")
    for glyph, _, head in INFIX:
        result = parse_mathematica(f"a{glyph}b")
        assert result.func == s.Function(head)
        assert result.args == (a, b)
        assert result != a * b
    assert tree("a*b") == ["Times", "a", "b"]
    assert tree("a∴b∴c∴d") == [
        "Therefore",
        "a",
        ["Therefore", "b", ["Therefore", "c", "d"]],
    ]


def test_star_operator_is_tokenized():
    assert tree("a ⋆ b") == ["Star", "a", "b"]


@pytest.mark.parametrize(
    "source, operand",
    [
        ("(x+y)?p", ["Plus", "x", "y"]),
        ("{a,b}?p", ["List", "a", "b"]),
        ("〈a,b〉?p", ["AngleBracket", "a", "b"]),
        ("f[x]?p", ["f", "x"]),
        ("f[x][y]?p", [["f", "x"], "y"]),
        ("f[[x]]?p", ["Part", "f", "x"]),
        ("f'[x]?p", [[["Derivative", "1"], "f"], "x"]),
        ("f''[x][y]?p", [[[["Derivative", "2"], "f"], "x"], "y"]),
    ],
)
def test_positional_operator_consumes_the_whole_left_operand(source, operand):
    assert tree(source) == ["PatternTest", operand, "p"]
