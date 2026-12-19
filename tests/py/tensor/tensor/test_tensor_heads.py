"""The tensor factories ``tensor_heads`` and ``tensor_indices``: name parsing,
results and errors against SymPy, and their public signatures."""

import importlib
import inspect

import pytest
import sympy_bela.sympy as R
from sympy.tensor.tensor import TensorIndexType as SL
from sympy.tensor.tensor import tensor_indices as source_indices
from sympy_bela.sympy.tensor.tensor import TensorIndexType as RL
from sympy_bela.sympy.tensor.tensor import tensor_indices as native_indices


def owner(root):
    return importlib.import_module(root + ".tensor.tensor")


def signature(value):
    if isinstance(value, (list, tuple)):
        return type(value).__name__, tuple(signature(v) for v in value)
    return type(value).__name__, str(value)


def test_tensor_heads_signature():
    actual, reference = owner("sympy_bela").tensor_heads, owner("sympy").tensor_heads
    assert inspect.signature(actual) == inspect.signature(reference)


def test_factory_signatures():
    assert str(inspect.signature(native_indices)) == "(s, typ)"
    assert str(inspect.signature(R.tensorproduct)) == "(*args)"


@pytest.mark.parametrize("names", ["A", "A B", "A,B", "A:3", "A:0", "a:c", "", "A,"])
@pytest.mark.parametrize("rank", [0, 1, 2])
def test_names_and_real_heads(names, rank):
    def run(root):
        module = owner(root)
        L = module.TensorIndexType("L", dim=3)
        try:
            result = module.tensor_heads(names, [L] * rank)
            return type(result).__name__, str(result)
        except ValueError as error:
            return type(error).__name__, str(error)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("value", [None, False, 1, [], (), object()])
def test_non_string_rejected_before_index_types(value):
    for root in ("sympy", "sympy_bela"):
        with pytest.raises(ValueError, match="expecting a string"):
            owner(root).tensor_heads(value, object())


@pytest.mark.parametrize(
    "names", ["i", "i,j", "i j", "i:3", "a:c", "i,", "i:0", r"i\,j"]
)
def test_tensor_indices_names_types_and_variance(names):
    source = source_indices(names, SL("L", dim=4))
    native = native_indices(s=names, typ=RL("L", dim=4))
    assert signature(native) == signature(source)
    for index in native if isinstance(native, list) else [native]:
        assert index.is_up
        assert index.tensor_index_type.dim == 4


@pytest.mark.parametrize("names", [None, 3, ["i"], "", "i,,j", "i:"])
def test_tensor_indices_source_errors(names):
    with pytest.raises(Exception) as expected:
        source_indices(names, SL("L"))
    with pytest.raises(type(expected.value)) as actual:
        native_indices(names, RL("L"))
    assert str(actual.value) == str(expected.value)
