"""Decline invalid differential towers without masking polynomial exceptions."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib
import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import outcome

CASES = json.loads(
    Path(__file__)
    .with_name("data")
    .joinpath("fuzz_nonfinite_exponential_towers_20261114.json")
    .read_text()
)


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["index"])
def test_original_bessel_integrals_match_live_sympy(row):
    assert outcome(row["case"], sympy_bela) == outcome(row["case"], sympy)


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["index"])
def test_direct_risch_declines_with_the_reference_exception(row):
    messages = []
    for library in (sympy, sympy_bela):
        integrate = importlib.import_module(
            f"{library.__name__}.integrals.risch"
        ).risch_integrate
        f = build(row["case"]["desc"], library)
        with pytest.raises(NotImplementedError) as error:
            integrate(f, library.Symbol("x"), separate_integral=True)
        messages.append(str(error.value))
    assert messages[0] == messages[1]


@pytest.mark.parametrize("coefficient", [-2, -1, 1, 2])
def test_finite_exponential_towers_keep_their_primitives(coefficient):
    values = []
    for library in (sympy, sympy_bela):
        x = library.Symbol("x")
        f = library.exp(coefficient * x)
        primitive = library.integrate(f, x, risch=True)
        assert library.simplify(library.diff(primitive, x) - f) == 0
        values.append(library.srepr(primitive))
    assert values[0] == values[1]
