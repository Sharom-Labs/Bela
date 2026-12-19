"""``functions.special.gamma_functions.intlike`` against SymPy."""

import importlib

import pytest
import sympy as sp
import sympy_bela.sympy as sr


def outcome(call):
    try:
        v = call()
        return (type(v).__name__, str(v))
    except Exception as e:  # noqa: BLE001 -- exact reference exception parity
        return (type(e).__name__, str(e))


@pytest.mark.parametrize(
    "value",
    [
        None,
        True,
        False,
        0,
        1,
        -1,
        3.0,
        3.5,
        float("inf"),
        float("nan"),
        "3",
        "x",
        2**100,
    ],
)
def test_intlike(value):
    def run(lib):
        fn = importlib.import_module(
            f"{lib.__name__}.functions.special.gamma_functions"
        ).intlike
        return outcome(lambda: fn(value))

    assert run(sr) == run(sp)
