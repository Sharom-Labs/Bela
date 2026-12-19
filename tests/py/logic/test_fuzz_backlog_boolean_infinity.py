"""Simplification must preserve Boolean truth at admitted infinite points."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import text

FIXTURE = json.loads(
    (Path(__file__).parent / "data/boolean_infinity_simplify.json").read_text()
)
CASES = FIXTURE["cases"]


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_complete_original_and_actual_shrunk_outcomes(row):
    reference = S.simplify(build(row["case"]["desc"], S))
    native = R.simplify(build(row["case"]["desc"], R))
    raw = ("ok", text(reference, S))
    actual = ("ok", text(native, R))
    assert raw == tuple(row["sympy"])
    archived = tuple(row["reviewed"])
    assert corrected(("simplify.boolean-infinity", row["id"]), raw) == archived
    if row["id"] == "original":
        y = R.Symbol("y")
        expected = R.Or(y <= R.Rational(-12, 5), y > R.Rational(2, 3))
        assert actual == ("ok", text(expected, R))
    else:
        assert actual == archived


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
@pytest.mark.parametrize("lib", [S, R], ids=["sympy", "sympy_bela"])
def test_independent_positive_infinity_truth_table(row, lib):
    y = lib.Symbol("y")
    original = build(row["case"]["desc"], lib)
    # The two predicates are (finite > negative infinity) and
    # (2/3 < positive infinity). Both are True, so their Equivalent
    # is True by its truth table, not by either simplifier's answer.
    assert (lib.Integer(6) > -lib.oo) is lib.true
    assert (lib.Rational(2, 3) < lib.oo) is lib.true
    assert original.subs(y, lib.oo) is lib.true
    after = lib.simplify(original).subs(y, lib.oo)
    assert after is (lib.false if lib is S else lib.true)


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
@pytest.mark.parametrize("lib", [S, R], ids=["sympy", "sympy_bela"])
def test_negative_infinity_is_a_preserved_control(row, lib):
    y = lib.Symbol("y")
    original = build(row["case"]["desc"], lib)
    # Both inequalities are False at negative infinity. Equivalent(False,
    # False) is True, in contrast to an Or or an exclusive-or.
    assert (lib.Integer(6) > lib.oo) is lib.false
    assert (lib.Rational(2, 3) < -lib.oo) is lib.false
    assert original.subs(y, -lib.oo) is lib.true
    assert lib.simplify(original).subs(y, -lib.oo) is lib.true


@pytest.mark.parametrize("lib", [S, R], ids=["sympy", "sympy_bela"])
@pytest.mark.parametrize(
    "numerator,denominator,expected",
    [(-10, 1, True), (0, 1, True), (1, 3, False), (2, 3, False), (1, 1, True)],
)
def test_exact_shrink_finite_truth_table(lib, numerator, denominator, expected):
    # For the integer-coefficient shrink, the truth table is exactly
    # y<=0 or y>2/3. No Float rounding or numerical tolerance is involved.
    row = next(row for row in CASES if row["id"] == "actual-shrink")
    y = lib.Symbol("y")
    value = lib.Rational(numerator, denominator)
    original = build(row["case"]["desc"], lib)
    wanted = lib.true if expected else lib.false
    assert original.subs(y, value) is wanted
    assert lib.simplify(original).subs(y, value) is wanted


def test_real_finite_symbol_has_no_domain_disagreement():
    outcomes = []
    for lib in (S, R):
        y = lib.Symbol("y", real=True)
        expression = lib.Equivalent(0 > -y, lib.Rational(2, 3) < y)
        outcomes.append(("ok", text(lib.simplify(expression), lib)))
    assert outcomes[0] == outcomes[1]
    assert (
        corrected(("simplify.boolean-infinity", "finite-control"), outcomes[0])
        == outcomes[0]
    )


@pytest.mark.parametrize("lib", [S, R], ids=["sympy", "sympy_bela"])
def test_explicit_extended_real_symbol_includes_positive_infinity(lib):
    # This domain explicitly admits both infinities. The counterexample
    # therefore does not depend on a default-symbol domain convention.
    y = lib.Symbol("y", extended_real=True)
    expression = lib.Equivalent(y > 0, lib.Rational(2, 3) < y)
    assert expression.subs(y, lib.oo) is lib.true
    after = lib.simplify(expression).subs(y, lib.oo)
    assert after is (lib.false if lib is S else lib.true)


def test_positive_scaled_terms_share_the_infinite_endpoint():
    x = R.Symbol("x", extended_real=True)
    original = R.Le(3 * x, x)
    for expr in (original, R.And(original, x > 0)):
        assert expr.subs(x, R.oo) is R.true
        assert R.simplify(expr).subs(x, R.oo) is R.true
        assert R.simplify(expr).subs(x, 1) is R.false


@pytest.mark.parametrize("upper", [(1, 3), (2, 3)])
def test_simplify_preserves_exact_dyadic_affine_boundary(upper):
    y = R.Symbol("y", extended_real=True)
    t = R.Float("-2.400001", 60)
    inequality = 6 > R.Float("-2.5", 5) * y
    relation = R.Equivalent(inequality, y > R.Rational(*upper))
    assert R.simplify(inequality).subs(y, t) is R.false
    assert relation.subs(y, t) is R.true
    simplified = R.simplify(relation)
    assert simplified.subs(y, t) is R.true
    assert simplified.subs(y, R.oo) is R.true
