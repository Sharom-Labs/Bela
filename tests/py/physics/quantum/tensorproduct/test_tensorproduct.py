"""TensorProduct doit and flatten against SymPy (beyond the guarded upstream
sympy/physics/quantum/tests/test_tensorproduct.py)."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_doit_on_factors_and_hints(lib):
    module = importlib.import_module(f"{lib}.physics.quantum.tensorproduct")
    operators = importlib.import_module(f"{lib}.physics.quantum.operator")
    commutators = importlib.import_module(f"{lib}.physics.quantum.commutator")
    A, B = operators.Operator("A"), operators.Operator("B")
    tensor = module.TensorProduct(commutators.Commutator(A, B), A)
    assert tensor.doit() == module.TensorProduct(A * B - B * A, A)
    assert tensor.doit(deep=False) == module.TensorProduct(A * B - B * A, A)
    assert module.TensorProduct(A, B).doit(unrecognized=True) == module.TensorProduct(
        A, B
    )


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_flatten_splits_commutative_parts(lib):
    root = import_compat(lib)
    module = importlib.import_module(f"{lib}.physics.quantum.tensorproduct")
    quantum = importlib.import_module(f"{lib}.physics.quantum.operator")
    x = root.Symbol("x")
    first, second = quantum.Operator("A"), quantum.Operator("B")
    cp, ncp = module.TensorProduct.flatten([2 * x * first * second, -3 * first])
    assert cp == [2, x, -1, 3]
    assert ncp == [first * second, first]
