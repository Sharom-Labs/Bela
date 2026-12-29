"""`evalf` of a special function at NaN or an infinity gives a value, NaN if
there is none. It neither raises nor runs forever."""

import pytest
import sympy_bela.sympy as sp

R = sp.Rational(1, 3)
NONFINITE = [sp.nan, sp.oo, -sp.oo, sp.zoo, sp.I * sp.oo, 1 + sp.I * sp.oo]
UNARY = [
    "erf",
    "erfc",
    "erfi",
    "erfinv",
    "Ei",
    "li",
    "Si",
    "Ci",
    "Shi",
    "Chi",
    "fresnels",
    "fresnelc",
    "airyai",
    "airybi",
    "airyaiprime",
    "airybiprime",
    "elliptic_k",
    "elliptic_e",
    "LambertW",
    "gamma",
    "loggamma",
    "digamma",
    "trigamma",
    "zeta",
    "dirichlet_eta",
    "harmonic",
    "catalan",
    "fibonacci",
]
WITH_ORDER = [
    "besselj",
    "bessely",
    "besseli",
    "besselk",
    "hankel1",
    "hankel2",
    "expint",
    "polylog",
    "zeta",
    "polygamma",
    "uppergamma",
    "lowergamma",
    "beta",
    "chebyshevt",
    "legendre",
    "hermite",
]


@pytest.mark.parametrize("name", UNARY)
def test_unary(name):
    for z in NONFINITE:
        getattr(sp, name)(z).evalf()


@pytest.mark.parametrize("name", WITH_ORDER)
def test_with_order(name):
    for order in (2, R):
        for z in NONFINITE:
            getattr(sp, name)(order, z).evalf()


def test_hypergeometric():
    for z in NONFINITE:
        sp.hyper((R,), (2, R / 2), z).evalf()
        sp.hyper((R, 1), (2, R / 2, 3), z).evalf()


def test_no_number_is_nan_and_undecided():
    x = sp.Symbol("x")
    value = sp.besselj(R, sp.I * sp.oo)
    assert value.evalf(2) is sp.nan
    assert sp.harmonic(sp.I * sp.oo).evalf() is sp.nan
    assert sp.Eq(value, 2) == sp.Eq(value, 2, evaluate=False)
    assert (x > value).free_symbols == {x}


def test_powers_of_a_missing_value():
    for base in (sp.besselj(0, sp.nan), sp.gamma(sp.I * sp.oo)):
        for exponent in (-7, -2, -1, 2, 7):
            assert (base**exponent).evalf() is sp.nan
