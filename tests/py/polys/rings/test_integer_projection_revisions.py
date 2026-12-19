"""Derived integer transport never becomes authority over a source mapping."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("package", ["sympy_bela", "sympy"])
def test_closed_projection_observes_alias_replacement_clear_and_large_integers(package):
    api = import_compat(package)
    ring = importlib.import_module(f"{package}.polys.rings").ring
    heugcd = importlib.import_module(f"{package}.polys.heuristicgcd").heugcd
    parent, x = ring("revision_alias", api.ZZ)
    value = x + 1
    alias = value
    for coefficient in [1, 7, 2**120, 3, 2]:
        dict.clear(alias)
        dict.update(alias, {(1,): coefficient, (0,): coefficient})
        for _ in range(2):
            gcd, left, right = heugcd(value, value)
            assert dict(gcd) == dict(value)
            assert gcd.ring is parent
            assert gcd * left == value == gcd * right


@pytest.mark.parametrize("power", [-1, 2**100])
def test_wide_exponent_rejection_and_recovery(power):
    import sympy_bela.sympy as sympy_bela
    from sympy_bela.sympy.polys.heuristicgcd import heugcd
    from sympy_bela.sympy.polys.rings import ring

    parent, x = ring("revision_machine_powers", sympy_bela.ZZ)
    value = x + 1
    dict.clear(value)
    dict.__setitem__(value, (power,), 2)
    with pytest.raises(NotImplementedError, match="requires machine-word exponents"):
        heugcd(value, value)
    dict.clear(value)
    dict.update(value, {(1,): 3, (0,): 3})
    gcd, left, right = heugcd(value, value)
    assert gcd.ring is parent
    assert dict(gcd) == dict(value)
    assert gcd * left == value == gcd * right


@pytest.mark.parametrize("package", ["sympy_bela", "sympy"])
def test_lcm_of_raw_updated_element(package):
    api = import_compat(package)
    ring = importlib.import_module(f"{package}.polys.rings").ring
    parent, _ = ring("revision_literal_domain", api.QQ)
    value = parent.zero
    dict.update(value, {(2,): 3, (0,): 3})
    for _ in range(2):
        result = value.lcm(value)
        assert result.ring is parent
        assert dict(result) == {(2,): 1, (0,): 1}
