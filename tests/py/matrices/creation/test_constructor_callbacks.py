"""A failing constructor callback propagates unchanged and stops construction."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("library", [sympy_bela, sympy])
@pytest.mark.parametrize("sparse", [False, True])
def test_constructor_propagates_original_callback_exception(library, sparse):
    constructor = library.SparseMatrix if sparse else library.Matrix
    sentinel = RuntimeError("constructor callback")
    calls = []

    def entry(i, j):
        calls.append((int(i), int(j)))
        if len(calls) == 3:
            raise sentinel
        return i + j

    with pytest.raises(RuntimeError) as caught:
        constructor(2, 3, entry)
    assert caught.value is sentinel
    assert len(calls) == 3
    assert str(constructor(1, 1, [7])) == "Matrix([[7]])"
