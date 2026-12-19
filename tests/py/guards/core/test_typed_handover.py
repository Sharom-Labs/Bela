"""The SymPy derivative works on compatibility objects."""

import sympy_bela.sympy as s


def test_derivative_is_available_on_compatibility_objects():
    x = s.Symbol("x")
    assert x.diff(x) == 1
