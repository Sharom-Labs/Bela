"""Held unary plus and postfix application have distinct syntactic contracts;
prefix ``--`` is PreDecrement and postfix ``--`` is Decrement."""

from fractions import Fraction

import pytest
import sympy
import sympy_bela.sympy as s
from sympy.parsing.mathematica import MathematicaParser as ReferenceParser
from sympy.parsing.mathematica import parse_mathematica as reference_parse
from sympy_bela.sympy.parsing.mathematica import (
    parse_mathematica,
    parse_mathematica_to_fullformlist,
)
from verified_sympy_bugs import corrected


def test_mathematica_unary_plus():
    # ``+x`` is ``Plus[x]``, but a unary plus heading a term of a ``+`` chain is
    # absorbed: ``a + +b`` and ``+a + b`` are both plain ``Plus[a, b]``.
    chain = parse_mathematica_to_fullformlist
    assert chain("+a") == ["Plus", "a"]
    assert chain("+f[x]") == ["Plus", ["f", "x"]]
    assert chain("a*+b") == ["Times", "a", ["Plus", "b"]]
    assert chain("a + +b") == ["Plus", "a", "b"]
    assert chain("+a + b") == ["Plus", "a", "b"]
    assert chain("+a - b") == ["Plus", "a", ["Times", "-1", "b"]]
    # after an infix ``-`` the term is negated, so the unary plus is kept
    assert chain("a-+b") == ["Plus", "a", ["Times", "-1", ["Plus", "b"]]]
    assert chain("-+a") == ["Times", "-1", ["Plus", "a"]]


@pytest.mark.parametrize(
    "source, expected",
    [
        ("a+b//f", ["f", ["Plus", "a", "b"]]),
        ("a//f+b", [["Plus", "f", "b"], "a"]),
        ("a//f[x]", [["f", "x"], "a"]),
        ("+a//f", ["f", ["Plus", "a"]]),
        ("a//+f", [["Plus", "f"], "a"]),
    ],
)
def test_postfix_application_reverses_operands_and_associates_left(source, expected):
    assert parse_mathematica_to_fullformlist(source) == expected


def test_application_has_independent_exact_value_and_order_certificates():
    x = s.Symbol("x")
    assert parse_mathematica("x//Sin//Cos") == s.cos(s.sin(x))
    assert parse_mathematica("8//Log2//Sqrt") == s.sqrt(3)
    assert parse_mathematica("256//Sqrt//Log2") == 4
    assert parse_mathematica("256//Log2//Sqrt") == 2 * s.sqrt(2)
    assert parse_mathematica("2+6//Sqrt") == s.sqrt(8)
    assert parse_mathematica("Pi//Sin") == 0


def evaluate_arithmetic(node, values):
    """Test-only exact interpreter; expected values are never read from bela."""
    if isinstance(node, str):
        return values[node] if node in values else Fraction(node)
    head, *children = node
    args = [evaluate_arithmetic(c, values) for c in children]
    if head == "Plus":
        return sum(args, Fraction(0))
    if head == "Times":
        result = Fraction(1)
        for arg in args:
            result *= arg
        return result
    if head == "Power":
        return args[0] ** args[1]
    raise AssertionError(head)


@pytest.mark.parametrize(
    "source, expected",
    [
        ("+a", Fraction(2, 3)),
        ("+a+b", Fraction(5, 12)),
        ("a + +b", Fraction(5, 12)),
        ("a-+b", Fraction(11, 12)),
        ("-+a", Fraction(-2, 3)),
        ("a*+b", Fraction(-1, 6)),
        ("+(a+b)^2", Fraction(25, 144)),
    ],
)
def test_unary_plus_value_certificates_do_not_replace_the_raw_shape_contract(
    source, expected
):
    values = {"a": Fraction(2, 3), "b": Fraction(-1, 4)}
    assert (
        evaluate_arithmetic(parse_mathematica_to_fullformlist(source), values)
        == expected
    )
    a, b = s.symbols("a b")
    assert parse_mathematica(source).subs(
        {a: s.Rational(2, 3), b: s.Rational(-1, 4)}
    ) == s.Rational(expected.numerator, expected.denominator)


def test_unary_plus_is_preserved_in_raw_syntax():
    assert parse_mathematica_to_fullformlist("+x") == ["Plus", "x"]
    assert parse_mathematica("+x") == s.Symbol("x")


# Wolfram --expr is PreDecrement[expr], not two arithmetic negations. Only
# symbolic FullForm preservation is added, not execution of assignments; the
# live SymPy 1.14 error is pinned separately from the independently defined
# tree.
PREDECREMENT_PAIRS = [
    ("--0", "PreDecrement[0]"),
    ("--1", "PreDecrement[1]"),
    ("--x", "PreDecrement[x]"),
    ("--10", "PreDecrement[10]"),
    ("z - --x", "z - PreDecrement[x]"),
    ("--3 + ArcSin[x/x]", "PreDecrement[3] + ArcSin[x/x]"),
    ("Sinh[1] - 10 - --2", "Sinh[1] - 10 - PreDecrement[2]"),
    ("--(2/3)", "PreDecrement[2/3]"),
    ("--Tan[2]", "PreDecrement[Tan[2]]"),
    ("--z", "PreDecrement[z]"),
    ("(--x)^3", "PreDecrement[x]^3"),
    ("--(1/Pi)", "PreDecrement[1/Pi]"),
]


def reference_form(text):
    parser = ReferenceParser()
    return parser._from_tokens_to_fullformlist(parser._from_mathematica_to_tokens(text))


@pytest.mark.parametrize(("short", "full"), PREDECREMENT_PAIRS)
def test_complete_reviewed_prefix_decrement_tree(short, full):
    try:
        old = ("ok", sympy.srepr(reference_parse(short)))
    except KeyError as error:
        old = (type(error).__name__, str(error))
    expected = corrected(("parse_mathematica.predecrement", short), old)
    assert expected == ("ok", sympy.srepr(reference_parse(full)))
    assert ("ok", s.srepr(parse_mathematica(short))) == expected
    assert parse_mathematica_to_fullformlist(short) == reference_form(full)
    assert str(parse_mathematica(short)) == str(reference_parse(full))


@pytest.mark.parametrize(
    ("short", "full"),
    [
        ("--2/3", "PreDecrement[2]/3"),
        ("--x^2", "PreDecrement[x]^2"),
        ("--(x^2)", "PreDecrement[x^2]"),
        ("--x!", "Factorial[PreDecrement[x]]"),
        ("--x--", "PreDecrement[Decrement[x]]"),
        ("----x^2", "PreDecrement[PreDecrement[x]]^2"),
        ("--f[x]", "PreDecrement[f[x]]"),
        ("--f'[x]", "Derivative[1][PreDecrement[f]][x]"),
        ("--f'[x]--", "Decrement[Derivative[1][PreDecrement[f]][x]]"),
        ("-- -x y", "PreDecrement[-x]*y"),
        ("x! -- y", "Decrement[Factorial[x]]*y"),
        ("!x! -- y", "Not[Decrement[Factorial[x]]*y]"),
        ("x!!--", "Decrement[Factorial2[x]]"),
        ("x---y", "Decrement[x]-y"),
        ("!x!", "Not[Factorial[x]]"),
        ("- -x", "Times[-1,Times[-1,x]]"),
    ],
)
def test_operand_roles_and_precedence_follow_explicit_fullform(short, full):
    assert parse_mathematica_to_fullformlist(short) == reference_form(full)


def test_prefix_decrement_reference_correction_fails_closed():
    with pytest.raises(AssertionError, match="drifted"):
        corrected(("parse_mathematica.predecrement", "--0"), ("ok", "changed"))
    unrelated = ("KeyError", "unrelated")
    assert (
        corrected(("parse_mathematica.predecrement", "--unreviewed"), unrelated)
        == unrelated
    )
