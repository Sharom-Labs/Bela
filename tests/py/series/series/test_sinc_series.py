"""Sinc series: retain all original 1.14 inputs, adopt #30562 explicitly."""

import json
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "sinc(x).nseries(x, 0, 4)",
    "sinc(2*x).nseries(x, 0, 4)",
    "sinc(x**2).nseries(x, 0, 3)",
    "sinc(x + 1).series(x, 0, 4)",
    "sinc(x + y).series(x, 0, 3)",
    "sinc(sin(x)).nseries(x, 0, 4)",
    "limit(sinc(x + 1), x, 0)",
]


def run(M, src):
    ns = dict(vars(M))
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"), q=M.Symbol("q", rational=True))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


MASTER = json.loads(
    Path(__file__).with_name("data").joinpath("sinc_series_master.json").read_text()
)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    expected = run(sympy, src)
    # Only source whitespace differs between the recorded oracle inputs and
    # this original table; output strings are compared without normalization.
    adopted = MASTER.get(src.replace(" ", ""))
    if adopted is not None:
        assert expected == adopted["sympy114"]
        expected = adopted["expected"]
    assert run(sympy_bela, src) == expected


@pytest.mark.parametrize("offset", [sympy_bela.S.Half, sympy_bela.S.One])
def test_sinc_series_preserves_specialization_at_zero_center(offset):
    x = sympy_bela.Symbol("x")
    r = sympy_bela.Symbol("r", real=True)
    d = sympy_bela.EulerGamma
    h = x - 1
    f = offset + sympy_bela.sinc(13 + r + d * x)
    with pytest.raises(NotImplementedError, match="possibly zero affine center"):
        f.series(x, 1, 6)
    actual = f.subs(r, -13 - d).series(x, 1, 6)
    assert actual == offset + 1 - d**2 * h**2 / 6 + d**4 * h**4 / 120 + sympy_bela.Order(
        h**6, (x, 1)
    )


def test_sinc_series_allows_a_proven_nonzero_center():
    x = sympy_bela.Symbol("x")
    p = sympy_bela.Symbol("p", positive=True)
    assert sympy_bela.sinc(p + x).series(x, 0, 1) == sympy_bela.sin(p) / p + sympy_bela.Order(x, x)


def test_sinc_nseries_keeps_a_possibly_zero_parameter_factor():
    x, y = sympy_bela.symbols("x y")
    f = sympy_bela.sinc((x + 1) * (y + 1))
    with pytest.raises(NotImplementedError, match="possibly zero parameter factor"):
        f.nseries(x, 0, 3)
    assert f.subs(y, -1).nseries(x, 0, 3) == 1
    assert f.subs(y, 0).nseries(x, 0, 3) == sympy_bela.sinc(x + 1).nseries(x, 0, 3)
