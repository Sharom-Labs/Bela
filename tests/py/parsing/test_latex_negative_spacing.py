"""TeX spacing control words must not be split into inequality plus letters."""

import pytest
from lark.exceptions import UnexpectedInput
from sympy_bela.sympy import Ne, cos, sin, symbols
from sympy_bela.sympy.parsing.latex.lark import parse_latex_lark

a, b, c = symbols("a b c")


@pytest.mark.parametrize(
    "spacing", [r"\negthinspace", r"\negmedspace", r"\negthickspace"]
)
@pytest.mark.parametrize(
    ("template", "expected"),
    [
        (r"a {spacing} b", a * b),
        (r"a{spacing} b", a * b),
        (r"(a+b) {spacing} (b+c)", (a + b) * (b + c)),
        (r"(a^{{2}}) {spacing} b", a**2 * b),
        (r"\frac{{a {spacing} b}}{{c}}", a * b / c),
        (r"\sin(a {spacing} b)", sin(a * b)),
        (r"\cos(a {spacing} b)", cos(a * b)),
        (r"a {spacing} b \ne c", Ne(a * b, c)),
        (r"a \neq b {spacing} c", Ne(a, b * c)),
    ],
)
def test_negative_spacing_is_ignored_without_inequality_ambiguity(
    spacing, template, expected
):
    assert parse_latex_lark(template.format(spacing=spacing)) == expected


@pytest.mark.parametrize("command", [r"\ne", r"\neq"])
@pytest.mark.parametrize("separator", [" ", "\n", "\t", "{}"])
def test_actual_inequality_control_words_still_parse(command, separator):
    # Empty groups are not supported expressions; braces around the operand
    # delimit a control word just as whitespace does in TeX.
    operand = "{b}" if separator == "{}" else separator + "b"
    assert parse_latex_lark("a " + command + operand) == Ne(a, b)


@pytest.mark.parametrize("command", [r"\ne", r"\neq"])
@pytest.mark.parametrize("suffix", ["a", "g", "space", "A", "Z"])
def test_unknown_longer_control_words_are_not_inequalities(command, suffix):
    with pytest.raises(UnexpectedInput):
        parse_latex_lark("a " + command + suffix + " b")
