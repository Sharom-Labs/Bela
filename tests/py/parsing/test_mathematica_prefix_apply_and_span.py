"""Application direction/precedence and span steps preserve source meaning."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.parsing.mathematica import parse_mathematica
from sympy_bela.sympy.parsing.mathematica import parse_mathematica_to_fullformlist as tree


@pytest.mark.parametrize(
    "source, expected",
    [
        ("a@b@c@d", ["a", ["b", ["c", "d"]]]),
        ("f@x^2", ["Power", ["f", "x"], "2"]),
        ("a^b@c", ["Power", "a", ["b", "c"]]),
        ("f@x+y", ["Plus", ["f", "x"], "y"]),
        ("f@(x+y)", ["f", ["Plus", "x", "y"]]),
        ("f@@g@x", ["Apply", "f", ["g", "x"]]),
        ("f@g@@x", ["Apply", ["f", "g"], "x"]),
        ("f@x[[1]]", ["f", ["Part", "x", "1"]]),
        ("f@x//g", ["g", ["f", "x"]]),
        ("f@- -x", ["f", ["Times", "-1", ["Times", "-1", "x"]]]),
        ("a[[b;;c;;d]]", ["Part", "a", ["Span", "b", "c", "d"]]),
        (
            "a+b;;c*d;;e^2",
            ["Span", ["Plus", "a", "b"], ["Times", "c", "d"], ["Power", "e", "2"]],
        ),
        ("(a;;b);c", ["CompoundExpression", ["Span", "a", "b"], "c"]),
    ],
)
def test_independent_application_and_span_golden_trees(source, expected):
    assert tree(source) == expected


def test_prefix_and_postfix_have_the_same_function_direction():
    for source, explicit in [
        ("Sin@Cos@x", "Sin[Cos[x]]"),
        ("x//Cos//Sin", "Sin[Cos[x]]"),
        ("f@(a+b)", "f[a+b]"),
    ]:
        assert tree(source) == tree(explicit)
        assert parse_mathematica(source) == parse_mathematica(explicit)
    x = s.Symbol("x")
    assert parse_mathematica("Sin@Cos@x") == s.sin(s.cos(x))


@pytest.mark.parametrize(
    "source, expected",
    [
        ("Sqrt@Log2@256", 2 * s.sqrt(2)),
        ("Log2@Sqrt@256", s.Integer(4)),
        ("(#+1&)@3", s.Integer(4)),
        ("(#^2+2 #+1&)@(-3)", s.Integer(4)),
        ("(#^2+2 #+1&)@(1/2)", s.Rational(9, 4)),
        ("Sin@Pi", s.Integer(0)),
    ],
)
def test_independent_exact_value_certificates(source, expected):
    assert parse_mathematica(source) == expected


def test_spans_remain_formal_and_do_not_execute_an_index_operation():
    a, b, c, d = s.symbols("a b c d")
    span, part = map(s.Function, ["Span", "Part"])
    assert parse_mathematica("a;;b;;c") == span(a, b, c)
    assert parse_mathematica("a[[b;;c;;d]]") == part(a, span(b, c, d))
