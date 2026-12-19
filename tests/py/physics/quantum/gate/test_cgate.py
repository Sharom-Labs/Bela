"""CGate control evaluation and target matrices, against SymPy (the guarded
upstream sympy/physics/quantum/tests/test_gate.py::test_cgate only applies
CGate)."""

import importlib
import inspect
from types import SimpleNamespace

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("package", ["sympy", "sympy_bela"])
def test_eval_controls_propagates_qubit_errors_and_empty_controls(package):
    module = importlib.import_module(package + ".physics.quantum.gate")
    failure = ValueError("exact indexed error")

    class Qubit:
        def __getitem__(self, index):
            raise failure

    with pytest.raises(ValueError) as caught:
        module.CGate.eval_controls(SimpleNamespace(controls=[0]), Qubit())
    assert caught.value is failure
    assert module.CGate.eval_controls(SimpleNamespace(controls=()), None) is True


def test_eval_controls_on_qubits_and_lists():
    from sympy_bela.sympy.physics.quantum.gate import CGate, X
    from sympy_bela.sympy.physics.quantum.qubit import Qubit

    gate = CGate((0,), X(1))
    for qubit, expected in [
        (Qubit("11"), True),
        (Qubit("10"), False),
        ([1, 0], True),
        ([0, 1], False),
    ]:
        assert gate.eval_controls(qubit) is expected


def test_eval_controls_signature():
    import sympy.physics.quantum.gate as source
    import sympy_bela.sympy.physics.quantum.gate as actual

    assert str(inspect.signature(actual.CGate.eval_controls)) == str(
        inspect.signature(source.CGate.eval_controls)
    )


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_target_matrix_follows_target_and_normalization(lib):
    root = import_compat(lib)
    gate = importlib.import_module(f"{lib}.physics.quantum.gate")
    try:
        for target in [gate.X(0), gate.H(0)]:
            assert gate.CGate((1,), target).get_target_matrix() == (
                target.get_target_matrix()
            )
        with pytest.raises(
            NotImplementedError, match="get_target_matrix is not implemented in Gate"
        ):
            gate.CGate((1,), gate.Gate(0)).get_target_matrix()
        controlled = gate.CGate((1,), gate.H(0))
        gate.normalized(False)
        assert controlled.get_target_matrix() == root.Matrix([[1, 1], [1, -1]])
        gate.normalized(True)
        assert controlled.get_target_matrix() == gate.matrix_cache.get_matrix(
            "H", "sympy"
        )
    finally:
        gate.normalized(True)
