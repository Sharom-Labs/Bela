"""Retain the reviewed 1.14 fraction policy; master changed held structure.

All literal input/evaluate pairs in pinned master's test_issue_27832 and
test_evaluate_false_literal_fractions are covered, not just the first failure.
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy.parsing.sympy_parser import parse_expr as reference_parse
from sympy_bela.sympy.parsing.sympy_parser import parse_expr as native_parse

CASES = [
    ("(1+x)/2", False),
    ("+1/20", False),
    ("+cos(0)/10", False),
    ("-(-1)/10", False),
    ("-(1/2)", False),
    ("-(~0)/10", False),
    ("-1/2", False),
    ("-sqrt(2)/3", False),
    ("-sqrt(2)/3 + 1/3 - 1/2", False),
    ("-sqrt(7)/2 + 1/3 - 1/2", False),
    ("0/5", False),
    ("1*(2/4)", False),
    ("1*1**-1", False),
    ("1*1/2", False),
    ("1*2/4", False),
    ("1/0", False),
    ("1/1", False),
    ("1/10 * 4", False),
    ("1/2", False),
    ("1/x", False),
    ("11/2", False),
    ("2/4", False),
    ("2/4", True),
    ("2/4*3", False),
    ("3/1", False),
    ("3/2*4", False),
    ("x - 1/2", False),
    ("~(~1)/20", False),
]


@pytest.mark.parametrize("text,evaluate", CASES)
def test_complete_literal_fraction_input_corpus_matches_114(text, evaluate):
    actual = native_parse(text, evaluate=evaluate)
    expected = reference_parse(text, evaluate=evaluate)
    assert sympy_bela.srepr(actual) == sympy.srepr(expected)
    assert str(actual) == str(expected)
    assert sympy_bela.latex(actual) == sympy.latex(expected)
    assert sympy_bela.srepr(actual.doit()) == sympy.srepr(expected.doit())
