"""A circuit's user str must not replace Basic repr or printer output."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_gate_identity_str_repr_and_container_printers(lib):
    root = import_compat(lib)
    gates = importlib.import_module(f"{lib}.physics.quantum.gate")
    search = importlib.import_module(f"{lib}.physics.quantum.identitysearch")
    x = gates.X(0)
    identity = search.GateIdentity(x, x)
    expected = "GateIdentity(X(0), X(0))"
    assert str(identity) == "1"
    assert repr(identity) == expected
    assert root.sstr(identity) == expected
    assert repr({identity}) == "{" + expected + "}"
    assert repr([identity]) == "[" + expected + "]"
    assert repr(search.bfs_identity_search([x], 1, 2)) == "{" + expected + "}"
