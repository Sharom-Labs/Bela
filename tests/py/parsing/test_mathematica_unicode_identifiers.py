"""Unicode identifiers follow the running CPython XID database, not isalpha."""

import re
import sys
import unicodedata

import pytest
import sympy
import sympy_bela.sympy as s
from sympy_bela.sympy.parsing.mathematica import MathematicaParser, parse_mathematica


def test_exhaustive_runtime_literal_and_native_boundary_certificates():
    pattern = re.compile(MathematicaParser._literal)
    boundaries = {0, sys.maxunicode}
    previous = (False, False)
    for cp in range(sys.maxunicode + 1):
        c = chr(cp)
        start = c == "$" or (c != "_" and c.isidentifier())
        continuation = c in "$`" or (c != "_" and ("x" + c).isidentifier())
        assert bool(pattern.fullmatch(c)) == start, hex(cp)
        assert bool(pattern.fullmatch("x" + c)) == continuation, hex(cp)
        if (start, continuation) != previous:
            boundaries.update([cp - 1, cp, cp + 1])
        previous = (start, continuation)

    parser = MathematicaParser()
    for cp in sorted(boundaries):
        if not 0 <= cp <= sys.maxunicode or 0xD800 <= cp <= 0xDFFF:
            continue
        c = chr(cp)
        assert (parser._from_mathematica_to_tokens(c + "a") == [c + "a"]) == bool(
            pattern.fullmatch(c + "a")
        ), hex(cp)
        assert (parser._from_mathematica_to_tokens("a" + c) == ["a" + c]) == bool(
            pattern.fullmatch("a" + c)
        ), hex(cp)


@pytest.mark.parametrize("name", ["α", "東京", "λ١", "$α", "Other`β", "α\u0301"])
def test_unicode_identifier_tokens_and_operator_classification(name):
    parser = MathematicaParser()
    assert parser._from_mathematica_to_tokens(name) == [name]
    assert parser._is_op(name) is False


def test_unicode_mathematical_expression_has_independent_values():
    alpha, beta, foreign, dollar = map(s.Symbol, ["α", "β", "Other`β", "$α"])
    expression = parse_mathematica("2 α + Other`β - $α + β")
    assert expression == 2 * alpha + foreign - dollar + beta
    assert expression.subs({alpha: 3, beta: 5, foreign: 17, dollar: 11}) == 17
    assert parse_mathematica("φ[α] + φ'[α]") == s.Function("φ")(alpha) + s.Function(
        "φ"
    )(alpha).diff(alpha)
    assert parse_mathematica("Global`α + System`Sin[α]") == alpha + s.sin(alpha)


def test_unicode_versions_do_not_accept_future_characters():
    pattern = re.compile(MathematicaParser._literal)
    version = tuple(map(int, unicodedata.unidata_version.split(".")))
    assert bool(pattern.fullmatch("\U00011f02")) == (version >= (15, 0, 0))
    assert bool(pattern.fullmatch("\U0002ebf0")) == (version >= (15, 1, 0))
    assert bool(pattern.fullmatch("\U000105c0")) == (version >= (16, 0, 0))
    assert bool(pattern.fullmatch("\U00010940")) == (version >= (17, 0, 0))


def test_non_ascii_strings_and_comments_are_not_identifiers():
    parser = MathematicaParser()
    assert parser._from_mathematica_to_tokens('"α+β" + α (* φ[β] *)') == [
        ["_Str", "α+β"],
        "+",
        "α",
    ]


def test_new_runtime_scripts_are_usable_as_function_heads():
    x = s.Symbol("x")
    for name in ["\U0002ebf0", "\U000105c0", "\U00010940"]:
        if name.isidentifier():
            assert parse_mathematica(name + "[x]") == s.Function(name)(x)
            assert parse_mathematica("$" + name) == s.Symbol("$" + name)


def test_unicode_parentheses_are_multiplication_not_python_calls():
    from sympy.parsing.mathematica import parse_mathematica as old_parse

    cos_name, pi_name = s.Symbol("Cos"), s.Symbol("π")
    product = parse_mathematica("Cos(1/2 * π)")
    assert product == cos_name * pi_name / 2
    assert product.subs({cos_name: 3, pi_name: 4}) == 6
    assert parse_mathematica("Cos[1/2 * π]") == s.cos(pi_name / 2)
    assert old_parse("Cos(1/2 * π)") == sympy.Function("Cos")(sympy.Symbol("π") / 2)
