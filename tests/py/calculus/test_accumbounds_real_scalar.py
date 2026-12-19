"""A real interval cannot absorb a complex or unknown scalar."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from accumbounds_real_scalar_reference import reference_accumbounds_real_scalar
from module_namespace import public
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_ops import outcome
from just.fuzzing._fuzz_run import _clear

DATA = json.loads(
    (Path(__file__).parent / "data/accumbounds_real_scalar.json").read_text()
)


@pytest.mark.parametrize("name", DATA["cases"])
def test_complete_original_and_shrunk_calls(name):
    row = DATA["cases"][name]
    actual = outcome(row["case"], R)
    _clear(S)
    old = outcome(row["case"], S)
    assert old == row["old"]
    assert tuple(actual) == corrected(("bounds.real-scalar", name), old)
    assert actual == row["expected"]
    _clear(S)
    with reference_accumbounds_real_scalar() as hits:
        reviewed = outcome(row["case"], S)
    assert reviewed == actual and hits
    _clear(S)


@pytest.mark.parametrize("name", DATA["cases"])
def test_original_constructor_is_not_retargeted(name):
    row = DATA["cases"][name]
    case = dict(row["case"], op="srepr")
    assert outcome(case, S) == outcome(case, R) == row["construction"]


@pytest.mark.parametrize("name", DATA["primitive"])
def test_complex_and_unknown_products_remain_held(name):
    row = DATA["primitive"][name]
    actual = ("ok", R.srepr(eval(row["expression"], public(R))))
    _clear(S)
    old = ("ok", S.srepr(eval(row["expression"], public(S))))
    assert list(old) == row["old"]
    assert actual == corrected(("bounds.real-scalar", name), old)
    assert list(actual) == row["expected"]
    _clear(S)
    with reference_accumbounds_real_scalar() as hits:
        reviewed = ("ok", S.srepr(eval(row["expression"], public(S))))
    assert actual == reviewed and hits
    _clear(S)


@pytest.mark.parametrize(
    "scalar",
    [
        "0",
        "1",
        "-1",
        "2",
        "-2",
        "S.Half",
        "oo",
        "-oo",
        'Symbol("r", real=True)',
        'Symbol("r", positive=True)',
        'Symbol("r", negative=True)',
        "AccumBounds(-2,3)",
    ],
)
@pytest.mark.parametrize("reverse", [False, True])
def test_known_real_scalar_conventions_are_unchanged(scalar, reverse):
    expression = (
        f"({scalar})*AccumBounds(-oo,oo)"
        if reverse
        else f"AccumBounds(-oo,oo)*({scalar})"
    )
    actual = R.srepr(eval(expression, public(R)))
    _clear(S)
    old = S.srepr(eval(expression, public(S)))
    _clear(S)
    with reference_accumbounds_real_scalar() as hits:
        reviewed = S.srepr(eval(expression, public(S)))
    assert actual == reviewed == old and not hits
    _clear(S)


def test_exact_complex_witness_and_rigorous_hyperbolic_witness():
    # The documented universe is R U {-oo,oo}; 1 is in it, I is not.
    for lib in (S, R):
        assert lib.AccumBounds(-lib.oo, lib.oo).is_extended_real is True
        assert lib.I.is_extended_real is False


def test_unknown_scalar_specialization_keeps_the_imaginary_factor():
    z = R.Symbol("z")
    bounds = R.AccumBounds(-R.oo, R.oo)
    product = bounds * z
    assert R.srepr(product.subs(z, R.I)) == R.srepr(R.Mul(R.I, bounds))
    assert product.subs(z, R.I) != bounds


def test_literal_corrections_reject_reference_drift_and_do_not_waive_errors():
    with pytest.raises(AssertionError, match="reference drifted"):
        corrected(("bounds.real-scalar", "original"), ("err", "TypeError"))
    unlisted = ("err", "NotImplementedError")
    assert corrected(("bounds.real-scalar", "unlisted"), unlisted) == unlisted
