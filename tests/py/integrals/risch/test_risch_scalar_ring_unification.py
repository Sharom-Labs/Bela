"""PolyMatrix scalar fallback must unify full rings during Risch setup."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("offset,denominator", [(1, (2, 1)), (10, (28, 3))])
def test_risch_scalar_ring_unification(offset, denominator):
    def run(M):
        importlib.import_module(M.__name__ + ".core.cache").clear_cache()
        importlib.import_module(M.__name__ + ".core.random").seed(0)
        x = M.Symbol("x")
        p = M.Symbol("p", positive=True)
        r = M.Symbol("r", real=True)
        w = M.Symbol("w", nonzero=True)
        f = ((w + offset) / M.Rational(*denominator)) ** ((100 * p * r) ** M.exp(x))
        try:
            return "ok", M.srepr(M.integrate(f, x, risch=True))
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
