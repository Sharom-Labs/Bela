"""ratsimpmodprime (rational simplification modulo a prime ideal), against
SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "ratsimpmodprime((x + y**2 - 2)/(x + y**2 - y - 1), [x*y - 1], x, y, order='lex', quick=False)",
    "ratsimpmodprime((x + y**2 - 2)/(x + y**2 - y - 1), [x*y - 1], x, y, order='lex', polynomial=True)",
    "ratsimpmodprime((x**2 + y**2)/(x + y), [x**2 + y**2 - 1], x, y, order='grlex')",
]


def run(M, c):
    ns = public(M)
    ns["x"], ns["y"] = M.symbols("x y")
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
