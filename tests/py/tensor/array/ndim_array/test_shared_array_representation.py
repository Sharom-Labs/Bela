"""Required snapshot metadata that canonical packed expressions cannot retain."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr


@pytest.mark.parametrize("module", [sp, sr], ids=["reference", "sympy_bela"])
def test_equal_sparse_payloads_have_distinct_mapping_orders(module):
    x, y = module.symbols("x y")
    first = module.ImmutableSparseNDimArray({3: x, 1: y}, (4,))
    second = module.ImmutableSparseNDimArray({1: y, 3: x}, (4,))
    assert first == second
    assert first.args == second.args
    for array in (first, second):
        assert array.applyfunc(lambda value: value) == array


@pytest.mark.parametrize("module", [sp, sr], ids=["reference", "sympy_bela"])
@pytest.mark.parametrize("kind", ["MutableDenseNDimArray", "MutableSparseNDimArray"])
def test_valueless_mutable_receiver_rank_does_not_require_an_immutable_expression(
    module, kind
):
    array = getattr(module, kind)()
    assert array.shape == ()
    assert len(array) == 0
    assert array.rank() == 0
    # This is a representation proof, not an as_immutable error-parity claim:
    # bela currently says "Index not valid with an empty array", while the
    # reference says "arrays without shape need one scalar value". Batch 4's
    # diff/freezing path must preserve the reference error independently.
    with pytest.raises(ValueError):
        array.as_immutable()
