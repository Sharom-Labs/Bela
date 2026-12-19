"""Finite-domain solving cannot invert an exposed infinite scalar addend."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib
import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from support.references.nonfinite_equation_reference import (
    no_finite_zero,
    reference_nonfinite_equation,
)
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import outcome

DATA = json.loads(
    (Path(__file__).parent / "data/solveset_nonfinite_addends.json").read_text()
)
CASES = {row["id"]: row for row in DATA["cases"]}


@pytest.mark.parametrize("ident", CASES)
def test_complete_original_and_actual_minimum_match_defined_domain_source_rule(ident):
    row = CASES[ident]
    source = build(row["case"]["desc"], S)
    native = build(row["case"]["desc"], R)
    assert S.srepr(source) == R.srepr(native)
    assert no_finite_zero(source, S.S.Complexes)
    S.core.cache.clear_cache()
    assert outcome(row["case"], S) == row["sympy"]
    S.core.cache.clear_cache()
    implementation = importlib.import_module("sympy.solvers.solveset")
    original = implementation._solveset
    with reference_nonfinite_equation() as hits:
        expected = outcome(row["case"], S)
    assert implementation._solveset is original
    assert hits == row["hits"]
    assert expected == row["reviewed"] == ["ok", "EmptySet"]
    assert (
        tuple(outcome(row["case"], R))
        == corrected(("solveset.nonfinite-addend", ident), tuple(row["sympy"]))
        == tuple(expected)
    )
    S.core.cache.clear_cache()
    assert outcome(row["case"], S) == row["sympy"]


@pytest.mark.parametrize("module", [S, R], ids=["Source", "Native"])
def test_defined_finite_arithmetic_and_selected_piecewise_branch_survive(module):
    x, y = module.symbols("x y", real=True)
    for zero in [1 / module.oo, module.exp(-module.oo)]:
        assert module.solveset(zero, x, module.S.Complexes) == module.S.Complexes
    assert module.solveset(x + y, x, module.S.Complexes) == module.FiniteSet(-y)
    piecewise = module.Piecewise((0, x > 0), (module.zoo, True))
    assert module.solveset(piecewise, x, module.S.Reals) == module.Interval.open(
        0, module.oo
    )


@pytest.mark.parametrize(
    "row", DATA["compositions"], ids=lambda row: row["coefficient"]
)
def test_real_product_zeros_are_undefined_not_roots(row):
    x = S.Symbol("x")
    coefficient = S.sympify(row["coefficient"])
    expression = x * (x + coefficient)
    assert S.srepr(expression) == row["constructor"]
    assert expression.subs(x, 0) is S.nan
    S.core.cache.clear_cache()
    raw = ("ok", S.srepr(S.solveset(expression, x, S.S.Reals)))
    assert raw == tuple(row["old"])
    S.core.cache.clear_cache()
    with reference_nonfinite_equation() as hits:
        expected = ("ok", S.srepr(S.solveset(expression, x, S.S.Reals)))
    assert hits == row["hits"]
    assert expected == tuple(row["expected"]) == ("ok", "EmptySet")
    rx = R.Symbol("x")
    actual = (
        "ok",
        R.srepr(R.solveset(rx * (rx + R.sympify(row["coefficient"])), rx, R.S.Reals)),
    )
    assert (
        actual
        == corrected(
            (
                "solveset.nonfinite-product",
                row["coefficient"],
                row["source"],
                row["operation"],
            ),
            raw,
        )
        == expected
    )
    S.core.cache.clear_cache()
    assert ("ok", S.srepr(S.solveset(expression, x, S.S.Reals))) == raw
