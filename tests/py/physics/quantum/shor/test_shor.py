"""Shor helpers (ratioize, getr) against SymPy, beyond the small positive
inputs of the guarded upstream sympy/physics/quantum/tests/test_shor.py."""

import importlib

import pytest


@pytest.mark.parametrize(
    "args",
    [([1], 3), ([1, 2, 3], 5), ([1, 20, 3], 5), ([], 5), ([True], 5)],
)
def test_ratioize(args):
    outputs = []
    for library in ("sympy", "sympy_bela"):
        fn = importlib.import_module(library + ".physics.quantum.shor").ratioize
        try:
            value = fn(*args)
            outputs.append((type(value).__name__, str(value)))
        except (TypeError, ValueError, IndexError) as error:
            outputs.append((type(error).__name__, str(error)))
    assert outputs[0] == outputs[1]


def test_ratioize_returns_the_leaf_itself():
    from sympy_bela.sympy.physics.quantum.shor import ratioize

    class Token(int):
        pass

    leaf = Token(1)
    assert ratioize([leaf], 5) is leaf


@pytest.mark.parametrize(
    "x,y,limit",
    [(12, 17, 5), (-12, 17, 5), (12, -17, 5), (2**160 + 17, 2**159 + 3, 2**200)],
)
def test_getr_arbitrary_integers(x, y, limit):
    results = []
    for lib in ("sympy", "sympy_bela"):
        value = importlib.import_module(lib + ".physics.quantum.shor").getr(x, y, limit)
        results.append((type(value).__name__, str(value)))
    assert results[0] == results[1]
