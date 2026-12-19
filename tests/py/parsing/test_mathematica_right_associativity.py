"""Mixed right-associative links retain their own heads and precedence."""

import itertools
from fractions import Fraction

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.parsing.mathematica import parse_mathematica
from sympy_bela.sympy.parsing.mathematica import parse_mathematica_to_fullformlist as tree

GROUPS = [
    [("=", "Set"), (":=", "SetDelayed")],
    [("+=", "AddTo"), ("-=", "SubtractFrom"), ("*=", "TimesBy"), ("/=", "DivideBy")],
    [
        ("->", "Rule"),
        (":>", "RuleDelayed"),
        ("\uf522", "Rule"),
        ("\uf51f", "RuleDelayed"),
    ],
    [("@@", "Apply"), ("/@", "Map"), ("//@", "MapAll"), ("@@@", None)],
    [("^", "Power")],
]


def link(head, left, right):
    return [head, left, right] if head else ["Apply", left, right, ["List", "1"]]


@pytest.mark.parametrize("group", GROUPS)
def test_all_three_link_chains_against_explicit_right_fold(group):
    for links in itertools.product(group, repeat=3):
        operators, heads = zip(*links, strict=True)
        expected = "d"
        for left, head in reversed(list(zip("abc", heads, strict=True))):
            expected = link(head, left, expected)
        source = "a" + operators[0] + "b" + operators[1] + "c" + operators[2] + "d"
        assert tree(source) == expected, source
        # Explicit parentheses independently constrain the grouping.
        assert (
            tree(f"a {operators[0]} (b {operators[1]} (c {operators[2]} d))")
            == expected
        )


@pytest.mark.parametrize(
    "source, expected",
    [
        ("a = b += c", ["Set", "a", ["AddTo", "b", "c"]]),
        ("a += b = c", ["Set", ["AddTo", "a", "b"], "c"]),
        ("a *= b := c", ["SetDelayed", ["TimesBy", "a", "b"], "c"]),
        (
            "a = b := - -c",
            ["Set", "a", ["SetDelayed", "b", ["Times", "-1", ["Times", "-1", "c"]]]],
        ),
        ("a -> b :> ! !c", ["Rule", "a", ["RuleDelayed", "b", ["Not", ["Not", "c"]]]]),
    ],
)
def test_separate_precedences_and_pending_rightmost_operands(source, expected):
    assert tree(source) == expected


def assignment_value(node, values, trace):
    """Independent tiny assignment model; no native arithmetic/evaluator."""
    if isinstance(node, str):
        return values[node]
    head, name, right = node
    assert isinstance(name, str), "an already reduced link became the assignment target"
    value = assignment_value(right, values, trace)
    if head == "AddTo":
        value = values[name] + value
    elif head == "SubtractFrom":
        value = values[name] - value
    elif head == "TimesBy":
        value = values[name] * value
    elif head == "DivideBy":
        value = values[name] / value
    else:
        assert head == "Set"
    values[name] = value
    trace.append(name)
    return value


@pytest.mark.parametrize(
    "source, result, b",
    [
        ("a += b *= c", Fraction(14), Fraction(12)),
        ("a = b += c", Fraction(7), Fraction(7)),
        ("a *= b += c", Fraction(14), Fraction(7)),
        ("a -= b /= c", Fraction(5, 4), Fraction(3, 4)),
        ("a = b = c", Fraction(4), Fraction(4)),
    ],
)
def test_independent_exact_assignment_order_certificates(source, result, b):
    values = {"a": Fraction(2), "b": Fraction(3), "c": Fraction(4)}
    trace = []
    assert assignment_value(tree(source), values, trace) == result
    assert values == {"a": result, "b": b, "c": Fraction(4)}
    assert trace == ["b", "a"]


def test_unicode_rule_spellings_reach_the_same_symbolic_heads():
    assert tree(r"a\[Rule]b\[RuleDelayed]c") == ["Rule", "a", ["RuleDelayed", "b", "c"]]
    assert tree(r"{a\[Rule]1,b\[RuleDelayed]2}") == [
        "List",
        ["Rule", "a", "1"],
        ["RuleDelayed", "b", "2"],
    ]
    a, b = s.symbols("a b")
    assert parse_mathematica(r"a\[Rule]b") == s.Function("Rule")(a, b)
