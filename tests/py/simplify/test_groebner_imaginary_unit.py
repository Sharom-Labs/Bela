"""trigsimp(method="groebner") writes no symbol of its own."""

import pytest
from sympy_bela.sympy import I, cos, exp, sin, symbols, trigsimp

x, y = symbols("x y")


@pytest.mark.parametrize(
    "e",
    [exp(I * x) + exp(-I * x), I * x, I, I * y + sin(x) ** 2 + cos(x) ** 2, exp(I * x) * cos(x)],
)
def test_free_symbols(e):
    result = trigsimp(e, method="groebner")
    assert result.free_symbols <= e.free_symbols
    at = {x: 0.3, y: 0.7}
    assert abs((result - e).subs(at).evalf()) < 1e-12
