"""Matrix callbacks (applyfunc, simplify predicates): results, result classes
and original exceptions, compared with SymPy."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr


@pytest.mark.parametrize(
    "ctor",
    [
        "MutableDenseMatrix",
        "ImmutableDenseMatrix",
        "MutableSparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
def test_applyfunc_preserves_host_exception(ctor):
    for module in (sp, sr):

        class CallbackError(ValueError):
            pass

        error = CallbackError("original callback failure")

        def callback(_x, error=error):
            raise error

        with pytest.raises(CallbackError) as caught:
            getattr(module, ctor)([[1, 0]]).applyfunc(callback)
        assert caught.value is error
        with pytest.raises(TypeError, match="must be callable"):
            getattr(module, ctor)([]).applyfunc(None)


@pytest.mark.parametrize("ctor", ["MutableSparseMatrix", "ImmutableSparseMatrix"])
@pytest.mark.parametrize("mode", ["shift", "false", "float-zero"])
def test_sparse_applyfunc_does_not_visit_implicit_zeros(ctor, mode):
    results = []
    for module in (sp, sr):

        def callback(x, mode=mode):
            if mode == "false":
                return False
            if mode == "float-zero":
                return 0.0
            return x + 1

        result = getattr(module, ctor)([[2, 0], [2, 3]]).applyfunc(callback)
        results.append(list(map(str, result)))
    assert results[0] == results[1]


@pytest.mark.parametrize("ctor", ["MutableDenseMatrix", "ImmutableDenseMatrix"])
@pytest.mark.parametrize("mode", ["tuple", "string", "sympifiable"])
def test_applyfunc_sympifies_callback_results(ctor, mode):
    import importlib

    results = []
    for module in (sp, sr):
        clear_cache = importlib.import_module(
            module.__name__ + ".core.cache"
        ).clear_cache
        exceptions = importlib.import_module(module.__name__ + ".utilities.exceptions")

        class Convertible:
            def _sympy_(self, module=module):
                return module.Rational(1, 2)

        def callback(x, module=module, mode=mode, convertible=Convertible):
            if mode == "tuple":
                return (x, 1, True)
            if mode == "string":
                return "1/2"
            return convertible()

        for _ in range(2):
            clear_cache()
            with exceptions.ignore_warnings(exceptions.SymPyDeprecationWarning):
                result = getattr(module, ctor)([[2, 0], [2, 3]]).applyfunc(callback)
            results.append(
                (
                    type(result).__name__,
                    result.shape,
                    [(type(e).__name__, str(e)) for e in result],
                )
            )
    assert all(result == results[0] for result in results)


@pytest.mark.parametrize(
    "ctor",
    [
        "MutableDenseMatrix",
        "ImmutableDenseMatrix",
        "MutableSparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
@pytest.mark.parametrize("name", ["is_symmetric", "is_anti_symmetric"])
@pytest.mark.parametrize("data", [[[0, 2], [3, 0]], [[0, 0], [0, 0]], [], [[1, 2, 3]]])
@pytest.mark.parametrize(
    "mode", ["identity", "zero", "int-zero", "false", "none", "counter", "error"]
)
def test_predicate_callback_result_and_original_error(ctor, name, data, mode):
    results = []
    for module in (sp, sr):
        trace = []

        class CallbackError(ValueError):
            pass

        error = CallbackError("predicate callback failed")

        def callback(x, trace=trace, module=module, error=error):
            trace.append(str(x))
            if mode == "zero":
                return module.Integer(0)
            if mode == "int-zero":
                return 0
            if mode == "false":
                return False
            if mode == "none":
                return None
            if mode == "counter":
                return module.Symbol("z") if len(trace) == 1 else module.Integer(1)
            if mode == "error":
                raise error
            return x

        try:
            result = getattr(getattr(module, ctor)(data), name)(simplify=callback)
            outcome = (type(result).__name__, result)
        except Exception as caught:  # noqa: BLE001 - oracle data
            if isinstance(caught, CallbackError):
                assert caught is error
            outcome = (type(caught).__name__, str(caught))
        results.append(outcome)
    assert results[0] == results[1]
