"""Rounding series use substitution, not an unrequested directional limit."""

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
from just.fuzzing._fuzz_ops import apply, text

CASES = json.loads(
    Path(__file__)
    .with_name("data")
    .joinpath("fuzz_mod_series_20261114.json")
    .read_text()
)


@pytest.mark.parametrize("row", CASES, ids=lambda row: str(row["index"]))
def test_original_mod_series_match_live_reference(row):
    def run(module):
        case = row["case"]
        expression = build(case["desc"], module)
        return text(apply(case["op"], expression, case["arg"], module), module)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("function", ["floor", "ceiling"])
@pytest.mark.parametrize("direction", ["+", "-"])
def test_held_atan_rounding_series_matches_live_directional_reference(
    function, direction
):
    # 1.14's series leaves floor/ceiling(AccumBounds(...)) held. Its actual
    # one-sided limit and leading term agree on the unambiguous integer.
    # The adopted atan(zoo) policy must not lose that directional result.
    sx = sympy.Symbol("x", real=True)
    rx = sympy_bela.Symbol("x", real=True)
    reference = getattr(sympy, function)(sympy.atan(1 / sx))
    expected = sympy.limit(reference, sx, 0, dir=direction)
    cdir = 1 if direction == "+" else -1
    assert reference.as_leading_term(sx, cdir=cdir) == expected
    actual = getattr(sympy_bela, function)(sympy_bela.atan(1 / rx))
    assert text(actual.series(rx, 0, 3, dir=direction), sympy_bela) == text(expected, sympy)


@pytest.mark.parametrize("function", ["floor", "ceiling"])
@pytest.mark.parametrize("source", ["x", "-x", "1/x", "-1/x", "log(x)", "x/(1+x)"])
@pytest.mark.parametrize("direction", ["+", "-"])
def test_real_rounding_neighbors_keep_directional_behavior(function, source, direction):
    def run(module):
        x = module.Symbol("x")
        argument = eval(source, {**vars(module), "x": x})
        expression = getattr(module, function)(argument)
        try:
            result = module.series(expression, x, 0, 3, dir=direction)
        except ValueError as error:
            return "err", type(error).__name__, str(error)
        return "ok", text(result, module)

    assert run(sympy_bela) == run(sympy)
