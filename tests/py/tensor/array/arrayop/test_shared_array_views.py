"""Functional views retain subclass constructors and do not alias storage."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize(
    "kind", ["ImmutableDenseNDimArray", "ImmutableSparseNDimArray"]
)
def test_view_calls_subclass_constructor(kind):
    base = getattr(s, kind)

    class Custom(base):
        def __new__(cls, *args, **kwargs):
            return super().__new__(cls, *args, **kwargs)

    array = Custom([[1, 2], [3, 4]])
    transposed = array.transpose()
    assert type(transposed) is Custom
    reshaped = array.reshape(4)
    assert type(reshaped) is Custom


@pytest.mark.parametrize("sparse", [False, True])
def test_conversion_and_transpose_do_not_alias_mutable_source(sparse):
    cls = s.MutableSparseNDimArray if sparse else s.MutableDenseNDimArray
    source = cls([[1, 2], [3, 4]])
    frozen = source.as_immutable()
    transposed = source.transpose()
    source[0, 0] = 9
    assert frozen[0, 0] == 1
    assert transposed[0, 0] == 1
    transposed[0, 0] = 7
    assert source[0, 0] == 9
