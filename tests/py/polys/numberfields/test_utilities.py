"""``sympy.polys.numberfields.utilities``: AlgIntPowers, isolate, is_int."""

import importlib
import pickle

import pytest
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from sympy_bela.sympy import QQ, ZZ, Rational, sqrt
from sympy_bela.sympy.polys.numberfields.utilities import AlgIntPowers, is_int, isolate


@pytest.fixture(params=["sympy", "sympy_bela"])
def library(request):
    return import_compat(request.param)


def algint_powers(library):
    return importlib.import_module(
        f"{library.__name__}.polys.numberfields.utilities"
    ).AlgIntPowers


def test_algint_first_powers_are_not_cache_rows(library):
    x = library.Symbol("x")
    powers = algint_powers(library)(library.Poly(x**2 - 2, x), modulus=5)
    assert powers[0] == [1, 0]
    assert powers[1] == [0, 1]
    assert powers[0] is not powers[0]
    assert powers[8] == [1, 0]
    assert powers.red(-7) == 3


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_algint_pickle_public_state(library, protocol):
    x = library.Symbol("x")
    cls = algint_powers(library)
    powers = cls(library.Poly(x**2 - 2, x), modulus=5)
    powers.get(6)
    powers.extra = powers.powers_n_and_up
    if protocol < 2:
        with pytest.raises(
            NotImplementedError, match="Only pickle protocol 2 or higher"
        ):
            pickle.dumps(powers, protocol)
        return
    restored = pickle.loads(pickle.dumps(powers, protocol))
    assert type(restored) is cls
    assert restored.extra is restored.powers_n_and_up
    assert restored[6] == powers[6]
    assert restored.max_so_far == powers.max_so_far


def test_power_cache_accepts_an_ordinary_list_subclass():
    cache_type = importlib.import_module("sympy_bela.sympy.core.cache")._cache
    x = sympy_bela.Symbol("x")
    powers = AlgIntPowers(sympy_bela.Poly(x**2 - 2, x))
    rows = cache_type(powers.powers_n_and_up)
    powers.powers_n_and_up = rows
    assert powers.get(7) == [0, 8]
    assert powers.powers_n_and_up is rows
    assert rows == [[2, 0], [0, 2], [4, 0], [0, 4], [8, 0], [0, 8]]


def test_isolate_fast_refinement():
    left, right = isolate(sqrt(2), eps=Rational(1, 100), fast=True)
    assert left < sqrt(2) < right
    assert right - left < Rational(1, 100)


def test_integer_classification():
    assert is_int(1) and is_int(True) and is_int(ZZ(2))
    assert not is_int(QQ(1, 2)) and not is_int("2")
