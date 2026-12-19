"""Reviewed reference replacements fail closed and never rewrite actual output."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import ast

import code_printer_adoptions as adoption
import pytest
import sympy as s


def test_exact_reference_replacement():
    x = s.Symbol("x")
    assert adoption.expected_code(-x / 2, "c89", {}, "-1.0/2.0*x") == "-(1.0/2.0)*x"
    with pytest.raises(ValueError, match="reference drift"):
        adoption.expected_code(-x / 2, "c89", {}, "unexpected")


def test_printer_and_settings_are_part_of_the_key():
    x = s.Symbol("x")
    assert adoption.expected_code(-x / 2, "not-a-printer", {}, "old") == "old"
    assert adoption.expected_code(-x / 2, "c89", {"precision": 77}, "old") == "old"


def _lambdify_reviews():
    # Reviewed lambdify replacements, then the frozen conjugation ones (whose
    # old reference is the earlier review's, when there is one).
    for index, (key, record) in enumerate(adoption.DATA["lambdify"].items()):
        yield pytest.param(
            key, record["before"], record["after"], id=f"lambdify-{index}"
        )
    for index, (key, record) in enumerate(adoption.CONJUGATE_DATA["lambdify"].items()):
        earlier = adoption.DATA["lambdify"].get(key)
        before = earlier["before"] if earlier else record["before"]
        yield pytest.param(key, before, record["after"], id=f"conjugate-{index}")


@pytest.mark.parametrize(("key", "before", "after"), _lambdify_reviews())
def test_lambdify_exact_reference_replacements_fail_closed(key, before, after):
    case = ast.literal_eval(key)
    assert adoption.expected_lambdify(case, ast.literal_eval(before)) == (
        ast.literal_eval(after)
    )
    with pytest.raises(ValueError, match="reference drift"):
        adoption.expected_lambdify(case, ("unreviewed", "reference change"))


def test_lambdify_unreviewed_cases_are_unchanged():
    marker = object()
    assert adoption.expected_lambdify(("unreviewed",), marker) is marker


def test_failing_fractional_part_printers_retain_exact_114_exceptions():
    for key, record in adoption.DATA["retained_lambdify_exceptions"].items():
        case = ast.literal_eval(key)
        before = ast.literal_eval(record["before"])
        assert key not in adoption.DATA["lambdify"]
        assert adoption.expected_lambdify(case, before) == before


def test_rust_reference_drift_is_not_normalized():
    with pytest.raises(ValueError, match="reference drift"):
        adoption.expected_rust("mul-rational", "unexpected")


def test_biomechanics_reference_drift_is_not_normalized():
    with pytest.raises(ValueError, match="reference drift"):
        adoption.expected_biomechanics(
            "FiberForceLengthActiveDeGroote2016", "unexpected"
        )
