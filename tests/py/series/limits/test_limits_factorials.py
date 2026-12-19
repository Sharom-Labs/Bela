"""Limits of rising and falling factorials whose second argument has a
finite limit: their tractable form is the gamma rewrite's."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "limit(ff(0, x), x, 0, '-')",
    "limit(ff(0, x), x, 0, '+')",
    "limit(rf(0, x), x, 1, '-')",
    "limit(rf(2, x), x, 1)",
    "limit(ff(3, x), x, 2, '-')",
    "limit(ff(0, Rational(2, 3)) + tan(x/k), x, oo)",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), k=M.Symbol("k", integer=True))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("direction", ["-", "+-"])
def test_sinc_limit_retains_real_order_excursions(direction):
    # Real-order falling factorials cannot be replaced by their integer samples.
    x = sympy_bela.Symbol("x")
    expression = 2 ** sympy_bela.sinc(sympy_bela.ff(10, x) + x - 1)
    assert sympy_bela.limit(expression, x, sympy_bela.oo, dir=direction) == sympy_bela.Limit(
        expression, x, sympy_bela.oo, dir=direction
    )
