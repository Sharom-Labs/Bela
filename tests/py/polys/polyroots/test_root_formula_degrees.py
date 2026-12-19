"""Closed formulas unpack exactly the same coefficient counts as SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("formula", ["quadratic", "cubic", "cubic_trig", "quartic"])
@pytest.mark.parametrize("degree", range(7))
def test_root_formula_degree(formula, degree):
    def run(M):
        roots = importlib.import_module(f"{M.__name__}.polys.polyroots")
        x = M.Symbol("x")
        poly = M.Poly(x**degree + 1, x)
        fn = getattr(roots, f"roots_{formula.removesuffix('_trig')}")
        try:
            result = fn(poly, trig=True) if formula.endswith("_trig") else fn(poly)
            return "ok", tuple(M.srepr(r) for r in result)
        except Exception as error:  # noqa: BLE001 - compare oracle exceptions
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("formula", ["quadratic", "cubic", "quartic"])
def test_zero_polynomial_formula(formula):
    errors = []
    for M in (sympy, sympy_bela):
        roots = importlib.import_module(f"{M.__name__}.polys.polyroots")
        x = M.Symbol("x")
        with pytest.raises(ValueError) as info:
            getattr(roots, f"roots_{formula}")(M.Poly(0, x))
        errors.append(str(info.value))
    assert errors[1] == errors[0]
