"""Deprecated generic mixins must not acquire RepMatrix's Expr-only mapping."""

import importlib
import warnings

import pytest
from compat_imports import import_compat


def _matrix(engine):
    mod = importlib.import_module(engine + ".matrices.common")
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        cls = type(
            "GenericMatrix",
            (mod._MinimalMatrix, mod._CastableMatrix, mod.MatrixOperations),
            {},
        )
    s = import_compat(engine)
    return cls(1, 3, [s.Symbol("x"), s.Symbol("x"), 0])


def test_generic_mapping_preserves_container_results_and_duplicate_calls():
    outcomes = []
    for engine in ("sympy", "sympy_bela"):
        m = _matrix(engine)
        calls = []

        def image(e, calls=calls):
            calls.append(str(e))
            return e, {e: e + 1}

        result = m.applyfunc(image)
        outcomes.append((calls, [str(e) for e in result], result.shape))
    assert outcomes[0] == outcomes[1]
    assert outcomes[1][0] == ["x", "x", "0"]


@pytest.mark.parametrize("engine", ["sympy", "sympy_bela"])
def test_generic_mapping_stops_on_original_callback_exception(engine):
    m = _matrix(engine)
    calls = []
    sentinel = ValueError("callback sentinel")

    def image(e):
        calls.append(e)
        raise sentinel

    with pytest.raises(ValueError) as caught:
        m.applyfunc(image)
    assert caught.value is sentinel
    assert len(calls) == 1
    with pytest.raises(TypeError, match="must be callable"):
        m.applyfunc(None)
