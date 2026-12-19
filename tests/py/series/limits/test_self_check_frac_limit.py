"""Arb exposed a reference limit that silently discarded a fractional part."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json
from fractions import Fraction

import pytest
import sympy as S
import sympy_bela.sympy as R
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import outcome
from just.fuzzing._fuzz_self_check import run
from just.referee._referee import Evaluator, acb, arb, parse, precision

CASES = json.loads(
    (Path(__file__).parent / "data" / "self_check_frac_limit.json").read_text()
)


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_reference_fractional_part_loss_is_explicitly_reviewed(row):
    wrong = tuple(outcome(row["case"], S))
    assert wrong == tuple(row["wrong"])
    expected = corrected(("limit.frac-constant", row["id"]), wrong)
    assert expected == tuple(row["right"])
    source = build(row["case"]["desc"], R)
    symbols = {symbol.name: symbol for symbol in source.free_symbols}
    x = symbols["x"]
    deferred = R.limit(source, x, 1, dir="+-")
    assert deferred == R.Limit(source, x, 1, dir="+-")
    if row["id"] == "original":
        values = {symbols["k"]: 2, symbols["r"]: R.Rational(1, 1067)}
        value = 8536 * (1067 * R.E - 2900)
    else:
        values = {symbols["k"]: 1, symbols["r"]: -R.Rational(678, 679)}
        value = R.Rational(677, 678)
    assert R.simplify(deferred.subs(values).doit() - value) == 0


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_live_inline_checker_certifies_reference_failure(row):
    results = {"sympy": outcome(row["case"], S), "sympy_bela": outcome(row["case"], R)}
    certificate = run(row["case"], results, budget=5)
    # The unspecialized limit is deferred, not certified as a closed form.
    assert certificate["sympy_bela"]["status"] == "unknown"
    assert certificate["sympy"]["status"] == "wrong"
    witness = certificate["sympy"]["witness"]
    assert witness["precision_bits"] >= 334
    assert witness["point"] and witness["difference_ball"]
    event = row["finding"]
    assert event["flags"] == ["self-check"]
    assert event["sympy_bug_candidate"] is True
    assert event["self_check"]["sympy"]["witness"]["point"] == witness["point"]


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_reference_drift_is_not_waived(row):
    with pytest.raises(AssertionError, match="reference drifted"):
        corrected(("limit.frac-constant", row["id"]), tuple(row["right"]))


def values_at(row, k, r):
    env = {
        symbol: {"x": acb(1), "k": acb(k), "r": acb(r)}[symbol.name]
        for symbol in build(row["case"]["desc"], S).free_symbols
    }
    evaluator = Evaluator(env)
    return evaluator(parse(row["wrong"][1])), evaluator(parse(row["right"][1]))


def test_original_witness_from_floor_definition_not_a_second_solver():
    with precision(384):
        # At x=1, k=2, r=1/1067: 2900 < E/r < 2901, strictly.
        # This branch stays continuous in a neighbourhood of x=1.
        u = arb(1).exp() * 1067
        assert arb(2900) < u < arb(2901)
        expected = 8536 * (u - 2900)
        wrong, native = values_at(CASES[0], 2, arb(1) / 1067)
        assert (native - expected).contains(0)
        assert not (wrong - expected).contains(0)
        assert (native - wrong).contains(-24754400)


def test_shrunk_witness_has_exact_rational_fractional_part():
    u = Fraction(-679, 678)
    assert u // 1 == -2
    assert u - (u // 1) == Fraction(677, 678)
    with precision(384):
        wrong, native = values_at(CASES[1], 1, -arb(678) / 679)
        assert (native - arb(677) / 678).contains(0)
        assert (native - wrong).contains(2)
        assert not (native - wrong).contains(0)


@pytest.mark.parametrize("function", ["frac", "exp"])
def test_regular_finite_limits_stay_quiet(function):
    # Legacy point encodings are 0/1/oo/-oo. Shift frac's argument, not
    # the point encoding, to test the regular half-integer neighbourhood.
    argument = (
        ["add", ["sym", "x"], ["rat", 1, 2]] if function == "frac" else ["sym", "x"]
    )
    case = {
        "kind": "expr",
        "op": "limit",
        "desc": ["fn", function, argument],
        "arg": ["0", "+-"],
    }
    results = {"sympy": outcome(case, S), "sympy_bela": outcome(case, R)}
    assert results["sympy"][0] == "ok"
    assert results["sympy"] == results["sympy_bela"]
    certificate = run(case, results, budget=5)
    assert certificate["sympy"]["status"] == certificate["sympy_bela"]["status"] == "passed"


def test_unlisted_fractional_part_outputs_are_not_rewritten():
    wrong = ("ok", "Symbol('unreviewed')")
    assert corrected(("limit.frac-constant", "unreviewed"), wrong) == wrong
