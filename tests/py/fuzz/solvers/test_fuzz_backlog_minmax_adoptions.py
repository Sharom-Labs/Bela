"""Complete legacy outcomes from the already adopted #28435 solve rewrite."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy_bela.sympy as R
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_ops import outcome
from just.fuzzing._fuzz_self_check import run

DATA = json.loads(
    (Path(__file__).parent / "data/minmax_backlog_adoptions.json").read_text()
)
CASES = DATA["cases"]


def sympy_outcome(stored, case):
    inputs = {key: case[key] for key in ("kind", "op", "arg", "desc")}

    def refresh():
        import sympy

        return outcome(inputs, sympy)

    return stored("outcome(case, sympy)", inputs, refresh)


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_whole_original_and_actual_shrunk_outcomes(row, stored_sympy_reference):
    raw = sympy_outcome(stored_sympy_reference, row["case"])
    actual = outcome(row["case"], R)
    assert raw == row["sympy"]
    assert actual == row["adopted"]
    assert corrected(("solve.minmax-master", row["id"]), raw) == tuple(actual)


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_constructor_phase_is_unchanged(row, stored_sympy_reference):
    case = dict(row["case"], op="srepr")
    old = sympy_outcome(stored_sympy_reference, case)
    assert old[0] == "ok"
    assert outcome(case, R) == old


@pytest.mark.parametrize(
    "ident,checked",
    [
        ("1794699727:207:original", 1),
        ("1794710309:46:original", 60),
        ("1794710309:46:actual-shrink", 20),
    ],
)
def test_substitution_certificates_are_nonvacuous(ident, checked):
    row = next(row for row in CASES if row["id"] == ident)
    check = run(row["case"], {"sympy_bela": outcome(row["case"], R)}, budget=5)
    assert check["sympy_bela"]["status"] == "passed"
    assert check["sympy_bela"]["checked"] >= checked


def test_small_minimum_has_exact_unique_root_and_maximum_has_no_zero():
    # On the real domain where these ordered extrema are defined,
    # Min(x,1)=0 iff x=0; Max(x,1)>=1 excludes every zero.
    x = R.Symbol("x", real=True)
    assert R.Min(0, 1) == 0
    assert R.Min(x, 1).subs(x, -1) == -1
    assert R.Min(x, 1).subs(x, 2) == 1
    assert R.Max(x, 1).subs(x, -1) == 1
    assert R.Max(x, 1).subs(x, 2) == 2
    x = R.Symbol("x")
    assert R.solve(R.Min(x, 1), x) == [0]
    assert R.solve(R.Max(x, 1), x) == []


def test_minimum_cosine_roots_follow_the_defining_branches():
    # solve's standard principal-period representatives, not a claim that
    # a finite list enumerates all periodic zeros.
    x = R.Symbol("x")
    roots = [R.S.Zero, R.pi / 2, 3 * R.pi / 2]
    for root in roots:
        assert R.Min(root, R.cos(root)) == 0
    assert R.solve(R.Min(x, R.cos(x)), x) == roots
    assert R.Min(x, R.cos(x)).subs(x, 1).is_zero is False
