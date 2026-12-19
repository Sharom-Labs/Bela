"""Homomorphism results own parents and retain engine image/kernel caches."""

import gc
import importlib

import pytest
import sympy_bela.sympy as s
from compat_imports import import_compat
from sympy_bela.sympy.polys.agca.homomorphisms import (
    FreeModuleHomomorphism,
    SubModuleHomomorphism,
    homomorphism,
)


def test_owned_homomorphism_composes_after_parent_collection():
    x = s.Symbol("x")
    enabled = gc.isenabled()
    gc.disable()
    try:
        free = s.QQ.old_poly_ring(x).free_module(2)
        h = homomorphism(free, free, [[x, 0], [0, 1]])
        sub = free.submodule([x, 0], [0, x])
        restricted = h.restrict_domain(sub)
        del free, sub
        # The new module and submodule have not aged out of generation zero.
        gc.collect(0)
    finally:
        if enabled:
            gc.enable()
    assert isinstance(h, FreeModuleHomomorphism)
    assert isinstance(restricted, SubModuleHomomorphism)
    assert h.is_injective()
    assert not h.is_surjective()
    assert h.kernel().is_zero()
    assert restricted.image().is_submodule(restricted.image())
    assert (h + h).is_injective()
    assert h.domain.identity_hom().is_isomorphism()


def test_module_maps_compose_with_shared_hom_queries():
    x = s.Symbol("x")
    free = s.QQ.old_poly_ring(x).free_module(2)
    sub = free.submodule([x, 0])
    quotient = free.quotient_module(sub)
    projection = quotient.quotient_hom()
    assert projection.is_surjective()
    assert projection.kernel().is_submodule(sub)
    assert sub.inclusion_hom().is_injective()
    assert quotient.identity_hom().is_isomorphism()


@pytest.mark.parametrize("library", ["sympy_bela", "sympy"])
def test_homomorphism_kernel_and_free_module_is_zero(library):
    lib = import_compat(library)
    x = lib.Symbol("x")
    ring = lib.QQ.old_poly_ring(x)
    module = ring.free_module(2)
    factory = importlib.import_module(
        library + ".polys.agca.homomorphisms"
    ).homomorphism
    hom = factory(module, module, [[x, 0], [0, 1]])
    assert hom.kernel().is_zero() is True
    assert module.is_zero() is False
    assert ring.free_module(0).is_zero() is True
