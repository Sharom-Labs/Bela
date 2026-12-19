"""sympy.codegen.approximations (SumApprox, SeriesApprox) against SymPy:
query on undefined functions and value under bounds and tolerances."""

import importlib
import sys

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def approximations(lib):
    return importlib.import_module(lib.__name__ + ".codegen.approximations")


@pytest.mark.parametrize("name", ["SumApprox", "SeriesApprox"])
def test_undefined_function_class_query_is_false(name):
    for lib in (sympy, sympy_bela):
        cls = getattr(approximations(lib), name)
        assert cls.query(None, lib.Function("f")) is False


@pytest.mark.parametrize(
    "expression", ["x+y", "1000+x", "1000+exp(x)", "1000+1/x", "1000+sin(x)"]
)
def test_sum_approximation_and_live_bound_updates(expression):
    outputs = []
    for lib in (sympy, sympy_bela):
        x = lib.Symbol("x")
        bounds = {x: (1, 2)}
        opt = approximations(lib).SumApprox(bounds, 0.01)
        result = opt.value(lib.sympify(expression))
        outputs.append(
            (str(result), sorted((str(k), str(v)) for k, v in bounds.items()))
        )
    assert outputs[0] == outputs[1]


def test_sum_approximation_without_sympy(monkeypatch):
    module = approximations(sympy_bela)
    monkeypatch.setitem(sys.modules, "sympy.codegen.approximations", None)
    monkeypatch.setitem(sys.modules, "sympy.calculus.singularities", None)
    x = sympy_bela.Symbol("x")
    term = sympy_bela.exp(x)
    bounds = {x: (1, 2)}
    assert module.SumApprox(bounds, 0.01).value(1000 + term) == 1000
    assert bounds[term] == (sympy_bela.E, sympy_bela.exp(2))


@pytest.mark.parametrize("expression", ["sin(x)", "exp(x)", "cos(x)", "sin(x+y)"])
@pytest.mark.parametrize("tolerance", [0.01, 1e-8])
def test_series_approximation(expression, tolerance):
    outputs = []
    for lib in (sympy, sympy_bela):
        x = lib.Symbol("x")
        opt = approximations(lib).SeriesApprox({x: (-0.1, 0.1)}, tolerance)
        outputs.append(str(opt.value(lib.sympify(expression))))
    assert outputs[0] == outputs[1]
