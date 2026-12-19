"""Positive and deliberately wrong answers, independent of the producer."""

import sys
from pathlib import Path

import pytest
import sympy_bela.sympy as s

sys.path[:0] = [str(Path(__file__).resolve().parents[4])]

from just.fuzzing._fuzz_extended_checks import check

x = s.Symbol("x")


@pytest.mark.parametrize("op", ["apart", "together", "cancel"])
def test_exact_rational_identity(op):
    f = (x**2 - 1) / (x - 1)
    # Removing a pole can be the intended CAS operation, but is not an
    # equivalence certificate for the original expression domain.
    assert check(s, op, f, [], {}, x + 1)["kind"] == "unknown"
    assert (
        check(s, op, (x + 2) / (x - 1), [], {}, 1 + 3 / (x - 1))["kind"]
        == "proven-by-exact-check"
    )
    wrong = check(s, op, f, [], {}, x - 1)
    assert wrong["kind"] == "refuted"
    assert wrong["counterexample"]["at"] != "1"


def test_trig_identity_uses_half_angle():
    f = s.sin(x) ** 2 + s.cos(x) ** 2
    assert (
        check(s, "trigsimp", f, [], {}, s.Integer(1))["kind"] == "proven-by-exact-check"
    )
    assert check(s, "trigsimp", f, [], {}, s.Integer(0))["kind"] == "refuted"


def test_rational_roots_validate_multiplicity_not_just_residual():
    f = (x - 1) * (x + 2) ** 2
    assert (
        check(s, "roots", f, [x], {}, {1: 1, -2: 2})["kind"] == "proven-by-exact-check"
    )
    assert check(s, "roots", f, [x], {}, {1: 2, -2: 1})["kind"] == "refuted"
    assert check(s, "roots", f, [x], {}, {1: 1})["kind"] == "unknown"


def test_rref_checks_rank_deficient_rectangular_rows_and_pivots():
    a = s.Matrix([[0, 1, 2], [0, 2, 4]])
    b = s.Matrix([[0, 1, 2], [0, 0, 0]])
    assert (
        check(s, "MatrixBase.rref", a, [], {}, (b, (1,)))["kind"]
        == "proven-by-exact-check"
    )
    assert check(s, "MatrixBase.rref", a, [], {}, (b, (0,)))["kind"] == "refuted"
    assert check(s, "MatrixBase.rref", a, [], {}, (a, (1,)))["kind"] == "refuted"
