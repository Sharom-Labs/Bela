"""``Tuple.index`` with odd start/stop arguments and ``Tuple.tuple_count``
over raw (``sympify=False``) entries, against SymPy."""

import importlib

import pytest
import sympy as sp
import sympy_bela.sympy as sr


def outcome(call):
    try:
        v = call()
        return ("ok", str(v))
    except Exception as e:  # noqa: BLE001 -- compare public exception classes/messages
        return (type(e).__name__, str(e))


@pytest.mark.parametrize(
    "start,stop",
    [
        (None, None),
        (0, None),
        (1, None),
        (-1, None),
        (-20, 3),
        (0, 1),
        (None, 3),
        (0, 0),
        (3, 1),
        (1.5, None),
        (10**100, None),
        (-(10**100), None),
    ],
)
def test_tuple_index(start, stop):
    def result(lib):
        x = lib.Symbol("x")
        return outcome(lambda: lib.Tuple(1, x, 1).index(1, start, stop))

    assert result(sr) == result(sp)


@pytest.mark.parametrize("raw", [False, True])
@pytest.mark.parametrize("text", ["x", "a", 1, True, None])
def test_tuple_count_raw(raw, text):
    def result(lib):
        x = lib.Symbol("x")
        values = (x, "a", 1, True, None) if raw else (x, "a", 1, True)
        t = lib.Tuple(*values, sympify=not raw)
        return outcome(lambda: t.tuple_count(x if text == "x" else text))

    assert result(sr) == result(sp)


def module(lib, suffix):
    return importlib.import_module(f"{lib.__name__}.{suffix}")


def test_tuple_wrapper_preserves_callback_identity_kwargs_and_errors():
    containers = module(sr, "core.containers")
    seen = []
    error = RuntimeError("co2 callback")

    @containers.tuple_wrapper
    def callback(*args, **kwargs):
        seen.append((args, kwargs))
        if kwargs.get("fail"):
            raise error
        return args

    marker = object()
    result = callback((1, 2), marker, label=marker)
    assert isinstance(result[0], sr.Tuple)
    assert result[1] is marker
    assert seen[-1][1]["label"] is marker
    with pytest.raises(RuntimeError) as caught:
        callback((), fail=True)
    assert caught.value is error
