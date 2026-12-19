"""An unsupported argument series must not become a numeric NaN in exp."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

from just.fuzzing._fuzz_ops import outcome

CASES = json.loads(
    Path(__file__)
    .with_name("data")
    .joinpath("fuzz_exponential_unknown_order_20261114.json")
    .read_text()
)


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["signature"])
def test_original_unknown_order_findings_match_live_reference(
    row, stored_sympy_reference
):
    case = row["case"]
    actual = outcome(case, sympy_bela)
    expected = stored_sympy_reference(
        "original fuzz series outcome: normalised text or exception class",
        case,
        lambda: outcome(case, sympy),
    )
    assert actual == expected


@pytest.mark.parametrize("function", ["besselj", "besseli", "besselk"])
@pytest.mark.parametrize("exponential", [False, True])
def test_variable_order_base_preserves_unsupported_exponent(
    function, exponential, stored_sympy_reference
):
    def run(module):
        x = module.Symbol("x")
        k = module.Symbol("k", integer=True)
        base = getattr(module, function)(x, 1)
        exponent = x ** module.sqrt(k)
        expression = (
            module.exp(exponent * module.log(base)) if exponential else base**exponent
        )
        try:
            return ["ok", module.srepr(expression.nseries(x, 0, 3))]
        except NotImplementedError as error:
            return ["err", type(error).__name__]

    actual = run(sympy_bela)
    expected = stored_sympy_reference(
        "nseries at zero to order three with variable-order Bessel base",
        {"function": function, "exponential": exponential},
        lambda: run(sympy),
    )
    assert actual == expected == ["err", "NotImplementedError"]
