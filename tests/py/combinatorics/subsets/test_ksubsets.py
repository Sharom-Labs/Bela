"""The subset stream against the live oracle and C adapter."""

import inspect

import pytest
import sympy.combinatorics.subsets as reference
import sympy_bela.sympy.combinatorics.subsets as actual


def test_table_and_signature():
    assert actual.ksubsets.__module__ == actual.__name__
    assert str(inspect.signature(actual.ksubsets)) == str(
        inspect.signature(reference.ksubsets)
    )


def outcome(f, pool, k):
    try:
        return list(f(pool, k))
    except (TypeError, ValueError, OverflowError, MemoryError) as error:
        return type(error).__name__, str(error)


@pytest.mark.parametrize(
    "pool,k",
    [
        ([], 0),
        ([1, 2, 3], 2),
        ([1, 1, 2], 2),
        ("abcd", 3),
        ([1], 3),
        ([1], -1),
        (4, 2),
        ([1], 1.5),
        ([1], 2**70),
        ([], 2**63 - 1),
        ([1, 2], True),
    ],
)
def test_live_outcomes(pool, k):
    expected = outcome(reference.ksubsets, pool, k)
    assert outcome(actual.ksubsets, pool, k) == expected


@pytest.mark.parametrize("f", [reference.ksubsets, actual.ksubsets])
def test_eager_pool_and_retained_elements(f):
    marker = []
    source = [marker, 7]
    stream = f(iter(source), 1)
    source.clear()
    marker.append(3)
    assert next(stream)[0] is marker
    assert list(stream) == [(7,)]


@pytest.mark.parametrize("kind", ["copy", "deepcopy", "pickle"])
def test_builtin_stream_copy_and_pickle(kind):
    import copy
    import pickle

    def observed(f):
        stream = f([1, 2, 3], 2)
        assert next(stream) == (1, 2)
        try:
            cloned = (
                pickle.loads(pickle.dumps(stream))
                if kind == "pickle"
                else getattr(copy, kind)(stream)
            )
            result = list(cloned)
        except TypeError as error:
            result = type(error).__name__, str(error)
        return result, list(stream)

    assert observed(actual.ksubsets) == observed(reference.ksubsets)
