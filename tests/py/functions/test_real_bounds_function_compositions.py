"""Complex and transcendental observations of the real-scalar bounds guard."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import importlib
import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from accumbounds_real_scalar_reference import reference_accumbounds_real_scalar
from module_namespace import public

from just.fuzzing._fuzz_run import _clear

CASES = json.loads(
    (Path(__file__).parent / "data/bounds_scalar_compositions.json").read_text()
)["cases"]


def run(spec, lib):
    ns = public(lib)
    ns.update(
        x=lib.Symbol("x"),
        r=lib.Symbol("r", real=True),
        A=lib.Symbol("A", commutative=False),
    )
    try:
        expr = eval(spec["source"], ns)
        if spec["kind"] == "complex":
            return ["ok", [lib.srepr(p) for p in expr.as_real_imag(deep=spec["deep"])]]
        if spec["kind"] == "hyperbolic":
            value = getattr(lib, spec["function"])(expr)
        elif spec["operation"] == "TR12":
            value = importlib.import_module(lib.__name__ + ".simplify.fu").TR12(expr)
        else:
            value = lib.trigsimp(expr, method=spec["operation"])
        return ["ok", lib.srepr(value)]
    except Exception as error:  # noqa: BLE001 - compare the complete outcome
        result = ["err", type(error).__name__]
        if spec["kind"] == "hyperbolic":
            result.append(str(error))
        return result


@pytest.mark.parametrize("row", CASES, ids=lambda row: str(row["id"]))
def test_entire_existing_observation_inherits_only_the_real_scalar_guard(row):
    actual = run(row["spec"], R)
    _clear(S)
    old = run(row["spec"], S)
    assert actual == row["expected"] and old == row["old"]
    _clear(S)
    with reference_accumbounds_real_scalar() as hits:
        assert run(row["spec"], S) == actual
        assert hits
    _clear(S)
    assert run(row["spec"], S) == old

    # Literal undefined sec(oo)/0 observations are pinned algorithm/protocol
    # results, not claimed as computed finite-point wrong answers.
