"""Finite-lower/infinite-upper Meijer dispatch and exact tail forms."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "integrand,lower",
    [
        ("exp(-x**2)", "1"),
        ("exp(-x**2)", "-1"),
        ("exp(-x**2)/sqrt(pi)", "-1"),
        ("exp(-x**2/2)/sqrt(2*pi)", "-1"),
        ("exp(-(x-2)**2)", "3"),
        ("exp(-(x-2)**2)", "1"),
        ("exp(-(x-2)**2)", "-1"),
        ("exp(-x**2/(2*a))", "3"),
        ("exp(-x**2/(2*a))", "-3"),
        ("x**(a-1)*exp(-x)", "3"),
        ("x**(a-1)*exp(-x)/gamma(a)", "3"),
        ("x**(a-1)*exp(-x)", "b"),
    ],
)
def test_meijer_tail_forms_match_sympy(integrand, lower):
    def run(M):
        mod = importlib.import_module(M.__name__ + ".integrals.meijerint")
        scope = {name: getattr(M, name) for name in ["exp", "gamma", "sqrt", "pi"]}
        scope.update(
            x=M.Symbol("x", real=True),
            a=M.Symbol("a", positive=True),
            b=M.Symbol("b", positive=True),
        )
        result = mod.meijerint_definite(
            eval(integrand, scope), scope["x"], eval(lower, scope), M.oo
        )
        if result is None:
            return None
        return tuple(M.srepr(e) for e in result)

    assert run(sympy_bela) == run(sympy)
