"""Seed 48 case 180: prove which ordered branch holds near x=1 from below."""

import json
from fractions import Fraction
from pathlib import Path

import pytest
import sympy_bela.sympy as sr

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import outcome

SEEDS = Path(__file__).parents[1] / "fuzz" / "document_seeds"
ROWS = json.loads((SEEDS / "fuzz-123-limit-piecewise.json").read_text(encoding="utf-8"))


@pytest.mark.parametrize("row", ROWS, ids=lambda row: row["signature"])
@pytest.mark.parametrize("kind", ["minimal", "original"])
def test_archived_limit_declines_the_wrong_reference(row, kind):
    # Each row's "sympy" field is SymPy 1.14's wrong answer, deliberately not
    # reproduced: docs/known-differences/piecewise-limits-discard-unknown-or-isolated-equality-branches.md
    assert outcome(row[kind], sr) == ["err", "NotImplementedError"]


def test_archived_witness_has_one_active_continuous_germ():
    r = Fraction(2135, 1261)
    z = Fraction(-1163, 1067)
    # cosh(6) > sum(6**(2*j)/(2*j)! for j=0..3). This proves the first
    # condition on the entire interval [3/4, 1], not just at the endpoint.
    cosh_lower = 1 + 18 + 54 + Fraction(324, 5)
    assert (6 - z) / cosh_lower < Fraction(9, 160)
    assert r + 36 > 0 and r > 1
    # atanh(r) on the principal sheet has imaginary part -pi/2 (r>1).
    # Neither the real cos(-3) nor the nonzero real denominator removes it.
    rr = sr.Rational(r.numerator, r.denominator)
    expected = (sr.atanh(rr) + sr.cos(-3)) / (rr + 36)
    assert sr.im(expected.rewrite(sr.log)).equals(-sr.pi / (2 * (rr + 36))) is True
    assert sr.im(expected).is_nonzero is True
    x = sr.Symbol("x")
    case = ROWS[0]["original"]
    expression = build(case["desc"], sr)
    values = {
        "e": 6,
        "k": 6,
        "o": -3,
        "r": sr.Rational(2135, 1261),
        "z": sr.Rational(-1163, 1067),
    }
    specialized = expression.xreplace(
        {p: sr.sympify(values[p.name]) for p in expression.free_symbols if p != x}
    )
    rr = values["r"]
    assert sr.limit(specialized, x, 1, dir="-") == (sr.atanh(rr) + sr.cos(-3)) / (
        rr + 36
    )


def test_minimized_ordered_branch_controls():
    x = sr.Symbol("x")
    k = sr.Symbol("k", integer=True)
    expression = sr.Piecewise((sr.S.Zero, x >= k), (x, True))
    # k=0 activates the first branch near 1; k=1 is still below the
    # threshold on the entire left side even though the endpoint is equal.
    assert sr.limit(expression.subs(k, 0), x, 1, dir="-") == 0
    assert sr.limit(expression.subs(k, 1), x, 1, dir="-") == 1
