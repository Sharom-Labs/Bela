"""MatrixCache formats, dtypes, copy and pickle, against live SymPy."""

import copy
import inspect
import pickle

import pytest
import sympy as sp
import sympy.physics.quantum.matrixcache as reference
import sympy_bela.sympy as sr
import sympy_bela.sympy.physics.quantum.matrixcache as ours


def outcome(call):
    try:
        return "ok", call()
    except Exception as error:  # noqa: BLE001 - compare the live oracle's exception
        return type(error).__name__, str(error)


@pytest.mark.parametrize(
    "name",
    [
        "__init__",
        "cache_matrix",
        "get_matrix",
    ],
)
def test_signatures(name):
    a, b = getattr(ours.MatrixCache, name), getattr(reference.MatrixCache, name)
    assert str(inspect.signature(a)) == str(inspect.signature(b))


@pytest.mark.parametrize("dtype", ["complex", "float64", None])
def test_formats_and_identity(dtype):
    def run(module, namespace):
        matrix = module.Matrix([[1, 2], [3, 4]])
        cache = namespace.MatrixCache(dtype)
        cache.cache_matrix("a", matrix)
        result = []
        for format in ("sympy", "numpy", "scipy.sparse"):

            def check(format=format):
                m = cache.get_matrix("a", format)
                again = cache.get_matrix("a", format)
                if format == "sympy":
                    return str(m), m is matrix, again is m
                array = m.toarray() if format == "scipy.sparse" else m
                return (
                    array.shape,
                    str(array.dtype),
                    [[str(x) for x in row] for row in array.tolist()],
                    again is m,
                )

            result.append(outcome(check))
        return result

    assert outcome(lambda: run(sr, ours)) == outcome(lambda: run(sp, reference))


def test_constructor_retains_dtype_without_coercion():
    marker = object()
    assert ours.MatrixCache(marker).dtype is marker
    assert reference.MatrixCache(marker).dtype is marker


@pytest.mark.parametrize(
    "name,format", [("missing", "sympy"), ("X", "sympy"), (None, 3)]
)
def test_missing_matrix_has_no_global_fallback(name, format):
    assert outcome(lambda: ours.MatrixCache().get_matrix(name, format)) == outcome(
        lambda: reference.MatrixCache().get_matrix(name, format)
    )


@pytest.mark.parametrize("deep", [False, True])
def test_copy_aliases(deep):
    def run(module, namespace):
        cache = namespace.MatrixCache()
        matrix = module.Matrix([[1, 2]])
        cache.cache_matrix("a", matrix)
        cloned = copy.deepcopy(cache) if deep else copy.copy(cache)
        cache.cache_matrix("b", matrix)
        result = cloned.get_matrix("a", "sympy")
        later = outcome(lambda: str(cloned.get_matrix("b", "sympy")))
        return result is matrix, str(result), later

    assert run(sr, ours) == run(sp, reference)


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_pickle(protocol):
    def run(module, namespace):
        cache = namespace.MatrixCache()
        cache.cache_matrix("a", module.Matrix([[1, 2]]))
        cloned = pickle.loads(pickle.dumps(cache, protocol))
        return str(cloned.get_matrix("a", "sympy")), cloned.dtype

    assert outcome(lambda: run(sr, ours)) == outcome(lambda: run(sp, reference))


def test_module_cache_is_eagerly_populated():
    for name in ("X", "eye2", "SWAP", "ZY"):
        assert str(ours.matrix_cache.get_matrix(name, "sympy")) == str(
            reference.matrix_cache.get_matrix(name, "sympy")
        )
