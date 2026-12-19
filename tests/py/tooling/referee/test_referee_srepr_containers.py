"""Decode real serialized containers without changing their mathematical kind."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
import sympy as S
import sympy_bela.sympy as R

pytest.importorskip("flint")

from just.fuzzing._fuzz_ops import outcome
from just.fuzzing._fuzz_self_check import finding, run
from just.referee._referee import Evaluator, Uncertified, parse

CASE = {
    "op": "expand",
    "kind": "expr",
    "desc": ["pw", ["int", 1], ["rel", "Gt", ["sym", "r"], ["int", 0]], ["int", 0]],
    "arg": None,
}


def test_piecewise_decodes_the_actual_pair_class_and_symbol_metadata():
    result = parse(
        "Piecewise(ExprCondPair(Integer(1), "
        "StrictGreaterThan(Symbol('r', real=True), Integer(0))), "
        "ExprCondPair(Integer(0), true))"
    )
    r = S.Symbol("r", real=True)
    assert result == S.Piecewise((1, r > 0), (0, True))
    assert result.free_symbols == {r}
    assert result.args[0].func.__name__ == "ExprCondPair"


@pytest.mark.parametrize("lib", [S, R], ids=["sympy", "sympy_bela"])
def test_live_piecewise_output_is_actually_checked_at_twenty_points(lib):
    observed = outcome(CASE, lib)
    assert observed[0] == "ok" and "ExprCondPair" in observed[1]
    check = run(CASE, {"sympy": observed, "sympy_bela": observed}, budget=5)
    for side in ("sympy", "sympy_bela"):
        assert check[side]["status"] == "passed"
        assert check[side]["checked"] == 20


def test_wrong_piecewise_emits_a_rigorous_shared_failure_not_a_parse_skip():
    r = S.Symbol("r", real=True)
    answer = ["ok", S.srepr(S.Piecewise((2, r > 0), (0, True)))]
    check = run(CASE, {"sympy": answer, "sympy_bela": answer}, budget=5)
    for side in ("sympy", "sympy_bela"):
        assert check[side]["status"] == "wrong"
        assert check[side]["witness"]["precision_bits"] >= 334
    record = finding(
        {"case": CASE, "sympy": answer, "sympy_bela": answer, "self_check": check}
    )
    assert record["flags"] == ["self-check"]
    assert record["sympy_bug_candidate"] is True
    assert record["sympy_has_same_failure"] is True


def test_accumulation_bounds_remain_an_interval_not_a_scalar():
    result = parse("AccumulationBounds(Integer(-1), Integer(1))")
    assert result == S.AccumBounds(-1, 1)
    assert isinstance(result, S.AccumBounds)
    with pytest.raises(Uncertified):
        Evaluator({})(result)
