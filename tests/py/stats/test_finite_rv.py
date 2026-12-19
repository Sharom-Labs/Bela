"""Finite random variables against SymPy: sorted CDFs, finite densities
(copy and pickle), product-space densities and method signatures."""

import copy
import importlib
import inspect
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy.stats.frv import FiniteDensity as ReferenceDensity
from sympy_bela import _sympy_bela
from sympy_bela.sympy.stats.frv import FiniteDensity


@pytest.mark.parametrize("python_float", [False, True])
def test_die_matches_live_sympy(python_float):
    import sympy.stats as expected
    import sympy_bela.sympy.stats as actual

    a, b = actual.Die("CDF9", 6), expected.Die("CDF9", 6)
    space = actual.pspace(a)
    result = space.sorted_cdf(a, python_float)
    assert str(result) == str(expected.pspace(b).sorted_cdf(b, python_float))
    assert [type(row[1]).__name__ for row in result] == [
        type(row[1]).__name__ for row in expected.pspace(b).sorted_cdf(b, python_float)
    ]


KEY = "sympy.stats.frv.FiniteDensity"


def seed():
    x = sympy_bela.Symbol("x")
    return (
        "object",
        KEY,
        (("dict", ((("value", x), ("value", sympy_bela.Rational(1, 2))),)),),
        (),
    )


def native(operation, *extra):
    return _sympy_bela._native_call_as_c(
        "_obj_fixture_call", (operation, (seed(), *extra), ()), {}
    )


@pytest.mark.parametrize("protocol", range(6))
def test_exported_finite_density_transfer_matches_source(protocol):
    def run(top, cls, density):
        payload = []
        density.first = payload
        density.second = payload
        shallow = copy.copy(density)
        deep = copy.deepcopy(density)
        assert type(shallow) is cls and type(deep) is cls
        assert shallow.first is density.first
        assert deep.first is deep.second and deep.first is not payload
        assert shallow == deep == density
        try:
            restored = pickle.loads(pickle.dumps(density, protocol))
        except Exception as error:  # noqa: BLE001 - source exception comparison
            return type(error).__name__, str(error)
        assert type(restored) is cls
        assert restored == density
        assert restored.first is restored.second and restored.first is not payload
        return "ok", str(restored(top.Symbol("x")))

    expected = run(
        sympy,
        ReferenceDensity,
        ReferenceDensity({sympy.Symbol("x"): sympy.Rational(1, 2)}),
    )
    assert run(sympy_bela, FiniteDensity, native("_obj_copy")) == expected


OPS = ["ProductFinitePSpace.compute_density", "FinitePSpace.prob_of"]


@pytest.mark.parametrize("name", OPS)
def test_finite_pspace_method_signatures(name):
    actual = importlib.import_module("sympy_bela.sympy.stats.frv")
    source = importlib.import_module("sympy.stats.frv")
    cls, method = name.split(".")
    fn = getattr(getattr(actual, cls), method)
    assert str(inspect.signature(fn)) == str(
        inspect.signature(getattr(getattr(source, cls), method))
    )


@pytest.mark.parametrize("as_c", [False, True])
def test_real_product_and_finite_density(as_c):
    from sympy_bela.sympy.stats import Die, pspace
    from sympy_bela.sympy.stats.frv import FiniteDensity, ProductFinitePSpace

    x, y = Die("density19_x", 2), Die("density19_y", 3)
    owner = ProductFinitePSpace(pspace(x), pspace(y))
    result = (
        _sympy_bela._native_call_as_c(OPS[0], (owner, x + y), {})
        if as_c
        else owner.compute_density(x + y)
    )
    assert type(result) is FiniteDensity
    assert result == {
        2: sympy_bela.Rational(1, 6),
        3: sympy_bela.Rational(1, 3),
        4: sympy_bela.Rational(1, 3),
        5: sympy_bela.Rational(1, 6),
    }


def test_single_finite_probability_space_returns_a_callable_density():
    from sympy_bela.sympy.stats import Die, pspace

    die = Die("D", 3)
    result = pspace(die).compute_density(die)
    third = sympy_bela.Rational(1, 3)
    assert isinstance(result, FiniteDensity)
    assert result.dict == {1: third, 2: third, 3: third}
    assert result(2) == third
    assert result(4) == 0
