"""`Rational` of strings, read natively for plain decimals and by
`fractions.Fraction` otherwise: the same values and errors as SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

STRINGS = [
    "1.5", "-0.25", "+2", ".5", "1.", "1e3", "15E-1", "-.5e+2", "0.0", "-0",
    "1/3", "1.5/2", "2/1.5", " 1 / 3 ", "-1/-2", "3/0", "0/0", "1/0.0",
    "1_000", "1_0.5", "١٢", "1e", "e5", ".", "", "1/2/3", "abc", "1.5.2",
    "123456789012345678901234567890.5", "1e30", "1e-30", "99999999999999999999/7",
    "inf", "nan", "  7  ",
]  # fmt: skip


def _result(m, *args):
    try:
        r = m.Rational(*args)
        return type(r).__name__, str(r)
    except Exception as e:  # noqa: BLE001
        return type(e).__name__, str(e)


@pytest.mark.parametrize("s", STRINGS)
def test_rational_string_matches_sympy(s):
    assert _result(sympy_bela, s) == _result(sympy, s)


@pytest.mark.parametrize(
    "p, q", [("1.5", "2"), ("1.5", 1.5), (2, "1.5"), ("1/3", "0.5")]
)
def test_rational_string_pair_matches_sympy(p, q):
    assert _result(sympy_bela, p, q) == _result(sympy, p, q)


def test_rational_decimal_format():
    assert format(sympy_bela.Rational(3, 2), ".1f") == "1.5"


@pytest.mark.parametrize(
    "exponent", [30370322717341, -30370322717341, 10**40, -(10**40)]
)
def test_exact_rational_refuses_astronomical_scales_but_cancels_equal_ones(exponent):
    with pytest.raises(OverflowError, match="exact decimal rational is too large"):
        sympy_bela.Rational(f"1e{exponent}")
    assert sympy_bela.Rational(f"0e{exponent}") == 0
    assert sympy_bela.Rational(f"3e{exponent}/2e{exponent}") == sympy_bela.Rational(3, 2)
