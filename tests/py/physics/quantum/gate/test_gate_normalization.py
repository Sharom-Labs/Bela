"""gate.normalized() switches the Hadamard matrix between 1/sqrt(2)-normalized
and unnormalized forms, seen through get_target_matrix and represent."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_normalized_switch_changes_hadamard_matrix(lib):
    root = import_compat(lib)
    gate = importlib.import_module(f"{lib}.physics.quantum.gate")
    represent = importlib.import_module(f"{lib}.physics.quantum.represent").represent
    unnormalized = root.Matrix([[1, 1], [1, -1]])
    try:
        assert gate.normalized(False) is None
        assert gate.H(0).get_target_matrix() == unnormalized
        assert represent(gate.H(0), nqubits=1) == unnormalized
        gate.normalized(True)
        normalized = gate.matrix_cache.get_matrix("H", "sympy")
        assert (normalized * root.sqrt(2)).applyfunc(root.simplify) == unnormalized
        assert gate.H(0).get_target_matrix() == normalized
        assert represent(gate.H(0), nqubits=1) == normalized
    finally:
        gate.normalized(True)
