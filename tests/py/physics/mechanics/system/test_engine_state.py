"""Source state frontiers to retain while moving the PH6 owner family."""

import copy
import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("root", ["sympy_bela", "sympy"])
def test_system_live_dictionary_copy_and_cache_reset(root):
    m = importlib.import_module(root + ".physics.mechanics")
    lib = import_compat(root)
    n = m.ReferenceFrame("N")
    obj = m.System(n)
    q = m.dynamicsymbols("q")
    obj.add_coordinates(q)
    assert copy.deepcopy(obj).q_ind == obj.q_ind
    with pytest.raises((TypeError, ValueError)):
        obj.add_coordinates(lib.Symbol("not_a_dynamic_coordinate"))
    assert obj.q_ind == lib.ImmutableMatrix([q])


@pytest.mark.parametrize("root", ["sympy_bela", "sympy"])
def test_symbolic_system_keeps_rhs_and_shared_default(root):
    m = importlib.import_module(root + ".physics.mechanics")
    lib = import_compat(root)
    q, u = m.dynamicsymbols("q u")
    rhs = lib.Matrix([u, -q])
    first = m.SymbolicSystem([q, u], rhs)
    assert first.comb_explicit_rhs is rhs
    assert copy.deepcopy(first).comb_explicit_rhs == rhs
