"""A failed real/imaginary split must stop solve before equality sampling."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("assumption", ["positive", "real", "negative"])
@pytest.mark.parametrize("operation", ["solve", "split", "split_deep"])
def test_complex_decomposition_failure(assumption, operation):
    def run(M):
        importlib.import_module(M.__name__ + ".core.cache").clear_cache()
        importlib.import_module(M.__name__ + ".core.random").seed(0)
        p = M.Symbol("p", **{assumption: True})
        f = M.sin(M.airyai(M.sqrt(p - 7)))
        try:
            if operation == "solve":
                result = M.solve(f)
            else:
                for _ in range(3):
                    _, f = f.as_real_imag(deep=operation == "split_deep")
                result = f
            return "ok", M.srepr(result)
        except Exception as error:  # noqa: BLE001
            return type(error).__name__

    assert run(sympy_bela) == run(sympy)
