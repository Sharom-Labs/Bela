"""PolyElement.new and .parent signatures and factory results against SymPy."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("name", ["new", "parent"])
def test_shared_signatures(name):
    ours = getattr(sympy_bela.polys.rings.PolyElement, name)
    assert inspect.signature(ours) == inspect.signature(
        getattr(sympy.polys.rings.PolyElement, name)
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
def test_normal_factory_mapping_is_independent(lib):
    ring, x = lib.polys.rings.ring("x", lib.ZZ)
    owner = x + 1
    result = owner.new({(2,): 5})
    assert result is not owner and result.ring is ring
    assert result == 5 * x**2
    result[(2,)] = ring.domain(7)
    assert owner == x + 1
    assert owner.parent().ring is ring
