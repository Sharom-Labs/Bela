"""Exact nonzero real tanh metadata must not require huge numeric probes."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from support.references.tanh_real_nonzero_reference import reference_tanh_real_nonzero
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import outcome
from just.fuzzing._fuzz_run import _clear

DATA = json.loads((Path(__file__).parent / "data/tanh_real_nonzero.json").read_text())
CASES = DATA["cases"]


@pytest.mark.parametrize("name", CASES)
def test_whole_original_and_actual_minimum(name):
    row = CASES[name]
    actual = outcome(row["case"], R)
    assert actual == row["expected"]
    assert row["before_native"] == ["err", "OverflowError"]
    _clear(S)
    raw = outcome(row["case"], S)
    # Both exact source outcomes were observed before the native fix.
    # Its assumptions traversal can avoid or enter the optional numeric path.
    assert raw in [row["expected"], row["source_error"]]
    if raw == row["source_error"]:
        assert tuple(actual) == corrected(("tanh.real-nonzero", name), raw)
    else:
        assert actual == raw
    _clear(S)
    with reference_tanh_real_nonzero() as hits:
        assert outcome(row["case"], S) == actual
        assert hits
    assert outcome(row["case"], S) in [row["expected"], row["source_error"]]


@pytest.mark.parametrize("name", CASES)
def test_complete_constructors_are_not_retargeted_or_rounded_to_one(name):
    row = CASES[name]
    case = dict(row["case"], op="srepr")
    assert outcome(case, R) == outcome(case, S) == row["construction"]
    for lib in (R, S):
        expr = build(row["case"]["desc"], lib)
        assert ["ok", lib.srepr(expr)] == row["expected"]
    assert "tanh(exp(Integer(18446744073709551617)))" in row["expected"][1]


@pytest.mark.parametrize(
    "assumptions",
    [{"positive": True}, {"negative": True}, {"real": True, "zero": False}],
)
def test_known_nonzero_real_argument_needs_no_numeric_sign_probe(assumptions):
    for lib in (R, S):
        x = lib.Symbol("x", **assumptions)
        if lib is S:
            _clear(S)
            with reference_tanh_real_nonzero() as hits:
                assert S.tanh(x).is_zero is False
                assert hits
        else:
            assert R.tanh(x).is_zero is False


@pytest.mark.parametrize("source", ["0", "I*pi", "-I*pi", "I*pi/2", "r", "z"])
def test_complex_periodic_zeros_poles_and_unknown_real_domain_are_unchanged(source):
    outputs = []
    for lib in (R, S):
        ns = {
            "I": lib.I,
            "pi": lib.pi,
            "r": lib.Symbol("r", real=True),
            "z": lib.Symbol("z"),
        }
        value = lib.tanh(eval(source, ns))
        if lib is S:
            _clear(S)
            with reference_tanh_real_nonzero() as hits:
                result = value.is_zero
                assert not hits
        else:
            result = value.is_zero
        outputs.append(result)
    assert outputs[0] == outputs[1]


def test_huge_finite_tanh_is_positive_without_claiming_it_is_exactly_one():
    # For finite t>0, tanh(t)=1-2/(exp(2*t)+1) lies strictly between 0 and 1.
    for lib in (R, S):
        expr = lib.tanh(lib.exp(lib.Integer(18446744073709551617)))
        if lib is S:
            _clear(S)
            with reference_tanh_real_nonzero() as hits:
                assert expr.is_zero is False
                assert hits
        else:
            assert expr.is_zero is False
