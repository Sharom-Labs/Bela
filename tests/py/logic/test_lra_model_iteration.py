"""LRA enumeration shares the native stream used by typed C SAT calls."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr


@pytest.mark.parametrize(
    "formula", ["x > 0", "(x > 0) & (x < 0)", "(x > 0) | (x < 0)", "False"]
)
def test_lra_models(formula):
    results = []
    for module in (sp, sr):
        x = module.Symbol("x")
        if formula == "False":
            expr = False
        elif formula == "x > 0":
            expr = x > 0
        elif "&" in formula:
            expr = (x > 0) & (x < 0)
        else:
            expr = (x > 0) | (x < 0)
        models = module.satisfiable(expr, all_models=True, use_lra_theory=True)
        assert type(models).__name__ == "generator"
        assert iter(models) is models
        rows = []
        for model in models:
            rows.append(
                False
                if model is False
                else tuple(sorted((str(key), value) for key, value in model.items()))
            )
        assert list(models) == []
        results.append(sorted(rows, key=repr))
    assert results[0] == results[1]
