"""``cancel`` and its noncommutative/Piecewise branch recurse into each
other once per nesting level: a deep enough expression raises
RecursionError, as SymPy's Python recursion does, instead of exhausting
the native stack."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _run(module, n):
    x, y = module.symbols("x y")
    e = x
    for i in range(n):
        e = module.Piecewise((e / 2 + 1, x > i), (y, True), evaluate=False) * y
    try:
        return "ok", module.srepr(module.cancel(e))
    except RecursionError:
        return "err", "RecursionError"


@pytest.mark.parametrize("n", [3, 30, 400, 3000])
def test_nested_piecewise_cancel(n, sympy_reference):
    expected = sympy_reference.expected_value(
        ("test_nested_piecewise_cancel", n), lambda: _run(sympy, n)
    )
    assert _run(sympy_bela, n) == tuple(expected)
