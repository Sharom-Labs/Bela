"""Nonfinite Number components must not enter polynomial field conversion."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import outcome, text

FIXTURE = json.loads(
    (Path(__file__).parent / "data/target_independent_solve.json").read_text()
)
CASES = FIXTURE["cases"]


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_complete_original_and_actual_shrink_outcomes(row):
    assert row["before_sympy"] == ["ok", "[]"]
    assert row["before_bela"] == ["err", "TypeError"]
    assert outcome(row["case"], S) == row["expected"]
    assert outcome(row["case"], R) == row["expected"]
    for lib in (S, R):
        expr = build(row["case"]["desc"], lib)
        assert lib.Symbol("x") not in expr.free_symbols


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
@pytest.mark.parametrize("flags", [{}, {"dict": True}, {"set": True}])
def test_empty_binding_output_modes(row, flags):
    results = []
    for lib in (S, R):
        expr = build(row["case"]["desc"], lib)
        results.append(text(lib.solve(expr, lib.Symbol("x"), **flags), lib))
    if flags == {"set": True} and results[0] == "[]":
        # Both forms say that there are no solutions.
        assert results[1] in ("[]", "([Symbol('x')], set{})")
        return
    assert results[0] == results[1]


@pytest.mark.parametrize(
    "constant", ["zero", "one", "parameter", "pi", "oo", "-oo", "nan", "I"]
)
@pytest.mark.parametrize("flags", [{}, {"dict": True}, {"set": True}])
def test_empty_binding_is_not_a_claim_that_the_equation_is_inconsistent(
    constant, flags
):
    # solve(0,x) and solve(1,x) both encode no explicit binding as [].
    # The early return must not assert that all parameter values are nonzero.
    outcomes = []
    for lib in (S, R):
        x, y = lib.symbols("x y")
        expr = {
            "zero": lib.Integer(0),
            "one": lib.Integer(1),
            "parameter": y,
            "pi": lib.pi,
            "oo": lib.oo,
            "-oo": -lib.oo,
            "nan": lib.nan,
            "I": lib.I,
        }[constant]
        outcomes.append(text(lib.solve(expr, x, **flags), lib))
    assert outcomes[0] == outcomes[1]


@pytest.mark.parametrize(
    "kind", ["dependent", "inferred", "system", "relation", "matrix"]
)
def test_target_and_equation_shape_controls(kind):
    results = []
    for lib in (S, R):
        x, y = lib.symbols("x y")
        if kind == "dependent":
            answer = lib.solve(x - y, x)
            assert answer == [y]
        elif kind == "inferred":
            answer = lib.solve(y - 2)
            assert answer == [lib.Integer(2)]
        elif kind == "system":
            answer = lib.solve([x - y, y - 2], [x, y])
        elif kind == "relation":
            answer = lib.solve(x > 0, x)
        else:
            answer = lib.solve(lib.Matrix([x - 1]), x)
        results.append(text(answer, lib))
    assert results[0] == results[1]


def test_number_class_is_not_synonymous_with_finite_number_storage():
    for lib in (S, R):
        for number in (lib.oo, -lib.oo, lib.nan, lib.Integer(0), lib.Float("0.5")):
            assert number.is_Number is True
        for other in (lib.pi, lib.I, lib.zoo):
            assert other.is_Number is False


@pytest.mark.parametrize("flags", [{}, {"dict": True}, {"set": True}])
def test_literal_nonfinite_component_is_not_sent_to_polynomial_field(flags):
    results = []
    for lib in (S, R):
        x = lib.Symbol("x")
        for bad in (lib.oo, -lib.oo, lib.nan):
            results.append(text(lib.solve([x - 1, bad], x, **flags), lib))
    assert results[:3] == results[3:]


def test_equations_are_not_reclassified_by_a_new_global_infinity_fact():
    for lib in (S, R):
        o = lib.Symbol("o", odd=True)
        expr = lib.oo + lib.I * o
        assert expr.has(o)
        assert not expr.is_number
        assert expr != 0
        assert lib.solve(expr, lib.Symbol("x")) == []
