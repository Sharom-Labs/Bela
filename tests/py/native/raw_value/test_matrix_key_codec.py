"""Live SymPy key-normalization parity, including retained slice identity."""

import itertools

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def outcome(call):
    try:
        return ("ok", call())
    except (TypeError, ValueError, IndexError, ZeroDivisionError) as exc:
        return (type(exc).__name__, str(exc))


@pytest.mark.parametrize("rows,cols", [(2, 3), (0, 0), (0, 3), (3, 0)])
def test_key_normalization(rows, cols):
    a = sympy_bela.zeros(rows, cols)
    b = sympy.zeros(rows, cols)
    keys = [None, 0, 1, -1, 6, -7, 1.5, 10**100, "x"]
    slices = [slice(None), slice(None, None, -1), slice(-4, 7, 2), slice(None, None, 0)]
    for key in keys + slices + list(itertools.product(keys + slices, repeat=2)):
        for method in ["key2ij", "key2bounds"]:
            actual = outcome(lambda method=method, key=key: getattr(a, method)(key))
            reference = outcome(lambda method=method, key=key: getattr(b, method)(key))
            assert actual == reference, (method, key, actual, reference)


def test_index_protocol():
    class Index:
        def __index__(self):
            return 1

    key = Index()
    for method in ["key2ij", "key2bounds"]:
        assert outcome(
            lambda method=method: getattr(sympy_bela.ones(3), method)((key, key))
        ) == outcome(lambda method=method: getattr(sympy.ones(3), method)((key, key)))
