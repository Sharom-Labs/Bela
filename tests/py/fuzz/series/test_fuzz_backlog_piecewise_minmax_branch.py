"""Do not certify Min/Max dominance from an unresolved Piecewise default."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R

from just.fuzzing._fuzz_ops import outcome

DATA = json.loads(
    (Path(__file__).parent / "data/piecewise_minmax_branch.json").read_text()
)


@pytest.mark.parametrize("which", ["original", "actual-minimum"])
def test_complete_original_and_actual_wrong_branch_shrink_are_refused(which):
    case = DATA["original"]["case"] if which == "original" else DATA["case"]
    assert outcome(case, S) == ["err", "NotImplementedError"]
    assert outcome(case, R) == ["err", "NotImplementedError"]


@pytest.mark.parametrize("op", ["series", "nseries"])
@pytest.mark.parametrize("function", ["Min", "Max"])
def test_unknown_parameter_condition_cannot_certify_a_dominator(op, function):
    x = R.Symbol("x")
    y = R.Symbol("y")
    r = R.Symbol("r", real=True)
    # Both signs of r are possible; an unresolved x+y<1 is not False.
    # Max uses the reflected equation to exercise the same proof in reverse.
    expression = R.Min(-1, R.Piecewise((r, x + y < 1), (x * r, True)))
    if function == "Max":
        expression = R.Max(1, R.Piecewise((-r, x + y < 1), (-x * r, True)))
    with pytest.raises(NotImplementedError):
        if op == "series":
            R.series(expression, x, 0, 3)
        else:
            expression.nseries(x, 0, 3)


@pytest.mark.parametrize(
    "direction,relation,active",
    [("+", "Gt", True), ("-", "Lt", True), ("+", "Lt", False), ("-", "Gt", False)],
)
def test_boundary_value_is_not_a_one_sided_condition_proof(direction, relation, active):
    x = R.Symbol("x")
    r = R.Symbol("r", real=True)
    expression = R.Min(-1, R.Piecewise((r, getattr(R, relation)(x, 0)), (0, True)))
    # The requested ray decides x>0/x<0 exactly. Keep that proof, rather
    # than forcing refusal or replacing the condition with its centre value.
    expected = R.Min(-1, r) if active else R.Integer(-1)
    assert R.series(expression, x, 0, 3, dir=direction) == expected


@pytest.mark.parametrize("direction", ["+", "-"])
def test_strict_continuous_margin_remains_usable(direction):
    x = R.Symbol("x")
    expression = R.Min(-1, R.Piecewise((-20, x < 1), (0, True)))
    # Preserve the existing conditional representation on the positive ray;
    # a sign certificate is not permission to globally rewrite its branches.
    expected = R.Piecewise((-20, x < 1), (0, True)) if direction == "+" else -20
    assert R.series(expression, x, 0, 3, dir=direction) == expected


def test_certified_equality_germ_and_parameter_only_branches_are_preserved():
    x = R.Symbol("x")
    r = R.Symbol("r", real=True)
    y = R.Symbol("y", real=True)
    expression = R.Min(-1, R.Piecewise((-20, R.Ne(x, r)), (0, True)))
    assert R.series(expression, x, 0, 3) == -20
    parameter_only = R.Min(-1, R.Piecewise((r, y < 0), (0, True)))
    assert R.series(parameter_only, x, 0, 3) == parameter_only


def test_ordinary_minmax_series_still_selects_the_proved_local_branch():
    x = R.Symbol("x")
    assert R.series(R.Min(x, 1), x, 0, 3) == x
    assert R.series(R.Max(x, 1), x, 0, 3) == 1
