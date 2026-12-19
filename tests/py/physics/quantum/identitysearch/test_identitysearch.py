"""Gate identity search against SymPy, beyond the guarded upstream
sympy/physics/quantum/tests/test_identitysearch.py, plus two deliberate fixes
of SymPy 1.14 defects (T**8 identity, zero matrix as a scalar)."""

import importlib

import pytest


def _modules(lib):
    gates = importlib.import_module(f"{lib}.physics.quantum.gate")
    search = importlib.import_module(f"{lib}.physics.quantum.identitysearch")
    return gates, search


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_bfs_identity_sets(lib):
    gates, module = _modules(lib)
    x, y, z = gates.X(0), gates.Y(0), gates.Z(0)
    result = module.bfs_identity_search([x, y], 1, 2)
    assert all(isinstance(value, module.GateIdentity) for value in result)
    assert {value.sequence for value in result} == {(x, x), (y, y)}
    assert module.bfs_identity_search([x], 1) == set()
    identities = module.bfs_identity_search([x, y, z], 1, 3, True)
    assert {value.sequence for value in identities} == {(x, x), (y, y), (z, z)}


def test_bfs_finds_eighth_t_power_identity():
    # SymPy 1.14 misses this identity although T**8 == 1 exactly.
    import sympy_bela.sympy as sympy_bela
    from sympy_bela.sympy.physics.quantum.gate import T
    from sympy_bela.sympy.physics.quantum.identitysearch import (
        GateIdentity,
        bfs_identity_search,
    )
    from sympy_bela.sympy.physics.quantum.represent import represent

    matrix = represent(T(0), nqubits=1) ** 8
    assert sympy_bela.simplify(matrix - sympy_bela.eye(2)) == sympy_bela.zeros(2)
    result = bfs_identity_search([T(0)], 1, 8)
    assert len(result) == 1
    identity = next(iter(result))
    assert isinstance(identity, GateIdentity)
    assert identity.sequence == (T(0),) * 8


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_is_degenerate_rejects_unrelated_circuit(lib):
    gates, module = _modules(lib)
    x, y, z = gates.X(0), gates.Y(0), gates.Z(0)
    assert module.is_degenerate({module.GateIdentity(x, y, z)}, (x, x)) is False


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_is_reducible_intervals(lib):
    gates, identity = _modules(lib)
    x, y, z = gates.X(0), gates.Y(0), gates.Z(0)
    assert identity.is_reducible((x, y, z), 1, 0, 3) is True
    assert identity.is_reducible((x, y, z), 1, 1, 3) is False
    assert identity.is_reducible(None, None, 2, 1) is False


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_random_identity_search_singletons_and_empty(lib):
    gates, search = _modules(lib)
    gate = gates.X(0)
    assert search.random_identity_search((gate,), 2, 1) == (gate, gate)
    assert search.random_identity_search((gate,), 1, 1) is None
    assert search.random_identity_search((), 0, 1) == ()
    assert search.random_identity_search((gate,), -1, 1) == ()


def test_zero_matrix_is_zero_times_identity():
    # SymPy 1.14 says False; 0 == 0*I, so the zero gate is a scalar matrix.
    import sympy_bela.sympy as sympy_bela
    from sympy_bela.sympy.physics.quantum.gate import UGate
    from sympy_bela.sympy.physics.quantum.identitysearch import (
        is_reducible,
        is_scalar_nonsparse_matrix,
        random_identity_search,
    )

    gate = UGate((0,), sympy_bela.zeros(2))
    assert is_scalar_nonsparse_matrix((gate,), 1, False) is True
    assert is_scalar_nonsparse_matrix((gate,), 1, True) is False
    assert is_reducible((gate,), 1, 0, 1) is True
    assert random_identity_search((gate,), 1, 1) == (gate,)
