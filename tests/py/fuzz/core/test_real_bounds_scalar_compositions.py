"""Complete core observations derived from the real-scalar interval guard."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from module_namespace import public

from just.fuzzing._fuzz_run import _clear

CASES = json.loads(
    (
        Path(__file__).resolve().parent / "data/bounds_scalar_compositions.json"
    ).read_text()
)["cases"]


def run(spec, lib):
    ns = public(lib)
    ns["x"] = lib.Symbol("x")
    try:
        if spec["kind"] == "derivative":
            value = lib.diff(eval(spec["source"], ns), ns["x"], spec["order"])
        else:
            ns["f"] = eval(
                f"Add(Mul({spec['common']},{spec['left']}),"
                f"Mul({spec['common']},{spec['right']}))",
                ns,
            )
            value = eval(spec["operation"], ns)
        return ["ok", lib.srepr(value)]
    except Exception as error:  # noqa: BLE001 - compare the complete outcome
        return ["err", type(error).__name__]


@pytest.mark.parametrize("row", CASES, ids=lambda row: str(row["id"]))
def test_complete_observation_matches_only_the_real_scalar_source_guard(row):
    actual = run(row["spec"], R)
    _clear(S)
    old = run(row["spec"], S)
    assert old == row["old"] and actual == row["expected"]

    # The input interval is not evaluated as one scalar Arb point, nor do
    # old AttributeError outcomes count as computed wrong scalar answers.
