"""Unknown earlier ordered conditions do not justify a default leading term."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import outcome

DATA = json.loads(
    Path(__file__)
    .with_name("data")
    .joinpath("piecewise_ordered_limit_selfcheck.json")
    .read_text()
)


@pytest.mark.parametrize("label", ["original", "minimum"])
def test_unknown_ordered_limit_does_not_return_a_false_default(label):
    row = DATA["original"] if label == "original" else DATA
    actual_reference = outcome(row["case"], S)
    assert actual_reference == row["sympy"]  # pin the actual wrong reference
    expected = corrected(("limit.piecewise-ordered", label), tuple(actual_reference))
    assert expected == ("err", "NotImplementedError")
    assert tuple(outcome(row["case"], R)) == expected


def test_unknown_earlier_condition_cannot_be_skipped_for_a_known_later_one():
    x = R.Symbol("x")
    y = R.Symbol("y", real=True)
    expression = R.Piecewise((2, x < y), (3, x < 1), (4, True))
    with pytest.raises(NotImplementedError):
        expression.as_leading_term(x)


def test_equal_branch_leading_terms_remain_usable():
    x = R.Symbol("x")
    y = R.Symbol("y", real=True)
    expression = R.Piecewise((1 + x, x < y), (1, True))
    assert expression.as_leading_term(x) == 1


@pytest.mark.parametrize("relation,expected", [("Lt", 2), ("Gt", 3)])
def test_decided_ordered_branches_keep_the_existing_leading_term(relation, expected):
    x = R.Symbol("x")
    expression = R.Piecewise((2 + x, getattr(R, relation)(x, 1)), (3, True))
    assert expression.as_leading_term(x) == expected


def test_nested_uncertified_branch_is_not_a_common_leading_term_proof():
    x = R.Symbol("x")
    y = R.Symbol("y", real=True)
    inner = R.Piecewise((1, x > 0), (x, True))
    expression = R.Piecewise((inner, x < y), (x + x**2, True))
    # At y=1, every sufficiently small positive x gives1, not leading x.
    with pytest.raises(NotImplementedError):
        expression.as_leading_term(x, cdir=1)


@pytest.mark.parametrize("label", ["original", "minimum"])
def test_valid_fixed_parameters_still_have_the_correct_computed_limit(label):
    from fractions import Fraction

    row = DATA["original"] if label == "original" else DATA
    expression = build(row["case"]["desc"], R)
    values = (
        DATA["independent_positive_degree_proof"]["point"]
        if label == "original"
        else {"o": "-1", "z": "2"}
    )
    replacements = {}
    for symbol in expression.free_symbols:
        if symbol.name in values:
            number = Fraction(values[symbol.name])
            replacements[symbol] = R.Rational(number.numerator, number.denominator)
    specialized = expression.subs(replacements)
    expected = R.Rational(484, 291) if label == "original" else R.Integer(0)
    assert R.limit(specialized, R.Symbol("x"), 1, dir="-") == expected
