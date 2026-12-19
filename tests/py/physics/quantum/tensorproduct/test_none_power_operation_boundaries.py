"""A quantum power returning None stays data until its consumer uses it."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("position", [0, 1])
@pytest.mark.parametrize("value", ["none", "inverse", "symbolic"])
def test_tensor_product_none_arguments(position, value):
    def run(M):
        Q = importlib.import_module(M.__name__ + ".physics.quantum")
        e = None
        if value == "inverse":
            e = Q.TensorProduct(Q.Ket("phi"), Q.Bra("phi")) ** -1
        elif value == "symbolic":
            e = Q.TensorProduct(Q.Ket("psi"), Q.Operator("A")) ** M.Symbol("x")
        args = [Q.Operator("B")]
        args.insert(position, e)
        try:
            return M.srepr(Q.TensorProduct(*args))
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, error.args

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("value", ["none", "symbolic", "true", "false"])
@pytest.mark.parametrize("hints", [{}, {"tensorproduct": True}, {"deep": False}])
def test_expand_reads_the_sympified_objects_method(value, hints):
    def run(M):
        Q = importlib.import_module(M.__name__ + ".physics.quantum")
        e = {"none": None, "true": True, "false": False}.get(value)
        if value == "symbolic":
            e = Q.TensorProduct(Q.Ket("psi"), Q.Operator("A")) ** M.Symbol("x")
        try:
            return M.srepr(M.expand(e, **hints))
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, error.args

    assert run(sympy_bela) == run(sympy)


def test_expand_reads_matrix_method_once():
    for M in (sympy, sympy_bela):

        class ForeignMatrix:
            __sympy__ = True
            is_Matrix = True

            def expand(self, *args, **kwargs):
                return 42

        e = ForeignMatrix()
        assert M.expand(e) == 42
