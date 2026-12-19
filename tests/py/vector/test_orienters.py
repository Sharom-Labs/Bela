"""Orienter's state/constructor protocol, compared with live SymPy."""

import copy
import importlib
import pickle

import pytest


def orienter(lib):
    return importlib.import_module(f"{lib}.vector.orienters").Orienter


def outcome(call):
    try:
        return ("ok", call())
    except Exception as e:  # noqa: BLE001 - compare source exception classes
        return (type(e).__name__, str(e))


@pytest.mark.parametrize("kwargs", [{"foo": 1}, {"args": 1}])
def test_constructor_errors(kwargs):
    assert outcome(lambda: orienter("sympy_bela")(**kwargs)) == outcome(
        lambda: orienter("sympy")(**kwargs)
    )


@pytest.mark.parametrize("copier", [copy.copy, copy.deepcopy])
def test_copy(copier):
    for lib in ("sympy", "sympy_bela"):
        C = orienter(lib)
        x = C(None)
        y = copier(x)
        assert y == x and type(y) is C


@pytest.mark.parametrize("protocol", range(6))
def test_pickle(protocol):
    results = []
    for lib in ("sympy", "sympy_bela"):
        C = orienter(lib)
        x = C(None)
        try:
            y = pickle.loads(pickle.dumps(x, protocol))
        except Exception as e:  # noqa: BLE001 - compare source exception classes
            results.append((type(e).__name__, str(e)))
        else:
            assert type(y) is C and y == x
            results.append(("ok",))
    assert results[0] == results[1]
