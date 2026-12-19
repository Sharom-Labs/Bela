"""Keep original non-unit-denominator fuzz cases and both apart modes."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

from just.fuzzing._fuzz_gen import build

CASES = json.loads(
    Path(__file__)
    .with_name("data")
    .joinpath("fuzz_apart_nonunit_20261114.json")
    .read_text()
)


@pytest.mark.parametrize("full", [False, True])
@pytest.mark.parametrize("row", CASES, ids=lambda row: str(row["index"]))
def test_apart_nonunit_matches_live_reference(row, full):
    def run(module):
        expression = build(row["case"]["desc"], module)
        try:
            result = module.apart(expression, module.Symbol("x"), full=full)
            return ["ok", module.srepr(result)]
        except Exception as error:  # noqa: BLE001 - compare exact public failure classes
            return ["err", type(error).__name__]

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("full", [False, True])
@pytest.mark.parametrize(
    "source",
    [
        "assoc_legendre(2,1,Symbol('e',extended_real=True))*zoo",
        "(-oo)**Rational(1,3)",
        "cbrt(-oo)",
        "GoldenRatio-x/0",
    ],
)
def test_opaque_or_algebraic_nonfinite_coefficients_keep_reference_error(source, full):
    def exception_name(module):
        x = module.Symbol("x")
        expression = eval(source, {**vars(module), "x": x})
        try:
            module.apart(expression, x, full=full)
        except Exception as error:  # noqa: BLE001 - compare public error class and text
            return type(error).__name__, str(error)
        return None

    expected = exception_name(sympy)
    assert expected[0] == "PolynomialDivisionFailed"
    assert exception_name(sympy_bela) == expected
