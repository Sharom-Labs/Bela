"""`latex(..., mul_symbol=obj)` with a non-string symbol, as SymPy's
`LatexPrinter` settings handle it: unhashable ones and ones without
`strip()` raise SymPy's errors."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


class Thin(str):
    pass


SYMBOLS = {
    "int": 1,
    "true": True,
    "list": [1],
    "str_subclass": Thin(" \\, "),
}


def _run(m, key):
    x, y = m.symbols("x y")
    try:
        return m.latex(2 * 3 * x * y, mul_symbol=SYMBOLS[key])
    except Exception as e:  # noqa: BLE001
        return type(e).__name__, str(e)


@pytest.mark.parametrize("key", sorted(SYMBOLS))
def test_mul_symbol_object_matches_sympy(key):
    assert _run(sympy_bela, key) == _run(sympy, key)
