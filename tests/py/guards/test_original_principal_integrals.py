"""Replay the seven original-size Abbasi suite refutations, not reductions."""

import json
from fractions import Fraction
from pathlib import Path

import pytest
import sympy as sp
import sympy_bela.sympy as sr

from just.referee._referee import Value, compare, neighbourhood

_ROWS = json.loads(
    (
        Path(__file__).parents[1] / "integrals/data/original_principal_sheets.json"
    ).read_text(encoding="utf-8")
)


_SLOW = {"blake-1695", "blake-1762", "blake-95", "hebisch-1056", "hebisch-9271"}


@pytest.mark.parametrize(
    "row",
    [
        pytest.param(
            row, id=row["id"], marks=pytest.mark.slow if row["id"] in _SLOW else ()
        )
        for row in _ROWS
    ],
)
def test_original_suite_sheet(row):
    assert sp.__version__ == "1.14.0"
    ref_x = sp.Symbol("x")
    ref_f = sp.sympify(row["input"])
    pinned = sp.sympify(row["strict"])

    def at(text):
        re, im = sp.sympify(text).as_real_imag()
        return {
            ref_x: Value(
                Fraction(int(re.p), int(re.q)),
                Fraction(int(im.p), int(im.q)),
                real=not im,
            )
        }

    point = at(row["witness"])
    # The pinned answer is wrong on an open neighbourhood, not just on a cut.
    assert compare(pinned.diff(ref_x), ref_f, neighbourhood(point)) == "different"

    x = sr.Symbol("x")
    f = sr.sympify(row["input"])
    answer = sr.integrate(f, x)
    assert f.integrate(x) == answer
    assert sr.Integral(f, x).doit() == answer
    if row["id"] == "hebisch-1056":
        assert answer == sr.Integral(f, x)
    else:
        derivative = sp.sympify(str(answer)).diff(ref_x)
        assert not derivative.has(sp.Integral)
        if row["id"] in {"blake-1695", "blake-1762"}:
            # Both inner phases, the exterior, and the overlap seam on the
            # real line. Exercise distinct cube-root sectors as well.
            for sample in ("1/2-I/7", "1/2+I/7", "-1/2+I/7", "0", "1", "2", "-2"):
                assert compare(derivative, ref_f, at(sample)) == "equal"
        else:
            # An exact zero numerator proves the same identity on the
            # fraction's domain without factoring or cancelling its denominator.
            numerator, _ = sp.together(derivative - ref_f).as_numer_denom()
            assert numerator.expand() == 0
        assert compare(derivative, ref_f, point) == "equal"
        assert compare(derivative + 1, ref_f, neighbourhood(point)) == "different"
