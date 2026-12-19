"""latex_escape matches SymPy on edge values and all character pairs."""

import importlib

import pytest


@pytest.mark.parametrize("value", ["", "α_β^2 & \\{}%$#~", 3, None, b"hello"])
def test_escape_reference(value):
    results = []
    for lib in ("sympy", "sympy_bela"):
        escape = importlib.import_module(f"{lib}.printing.latex").latex_escape
        try:
            results.append(("ok", escape(value)))
        except (AttributeError, TypeError) as exc:
            results.append((type(exc).__name__, str(exc)))
    assert results[0] == results[1]


def test_all_escape_pairs_against_reference():
    reference = importlib.import_module("sympy.printing.latex").latex_escape
    escape = importlib.import_module("sympy_bela.sympy.printing.latex").latex_escape
    alphabet = "\\&%$#_{}~^α\n"
    for left in alphabet:
        for right in alphabet:
            text = left + "abc" + right
            assert escape(text) == reference(text)
