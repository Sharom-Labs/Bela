"""``Mod.eval(p, q)`` (the class evaluation hook) and its signature, against
SymPy."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def outcome(call):
    try:
        return "result", repr(call())
    except Exception as error:  # noqa: BLE001 - compare the public exception contract
        return type(error).__name__, str(error)


@pytest.mark.parametrize(
    "p,q",
    [
        ("5", "3"),
        ("-5", "3"),
        ("5", "-3"),
        ("x", "y"),
        ("x+2", "x"),
        ("2*x", "4*x"),
        ("nan", "2"),
        ("oo", "3"),
        ("0", "x"),
        ("3/2", "1"),
        ("sin(x)", "2"),
        ("Mod(x,2)", "4"),
        ("x", "0"),
    ],
)
def test_mod_eval(p, q):
    def evaluate(lib):
        return lib.Mod.eval(p=lib.sympify(p), q=lib.sympify(q))

    assert outcome(lambda: evaluate(sympy_bela)) == outcome(lambda: evaluate(sympy))


def test_mod_eval_signature():
    assert str(inspect.signature(sympy_bela.Mod.eval)) == "(p, q)"
