"""Meijer splitting uses affine Wild matching, including partial matches."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

from just.fuzzing._fuzz_allow import normalize


@pytest.mark.parametrize(
    "source",
    [
        "hermite(nan,x)",
        "legendre(x,nan)",
        "besseli(nan,x)",
        "besselk(nan,x)",
        "lowergamma(x,nan)",
        "binomial(nan,x)",
        "legendre(nan,x)",
        "atan2(nan,x)",
        "hermite(2,x)",
        "besselj(0,x)",
        "exp(-2*(x-3)**2)",
        "sin(x+3)*x",
        "nan",
        "hermite(n,x+2)",
    ],
)
@pytest.mark.parametrize("operation", ["integrate", "meijerint_indefinite"])
def test_splitting_pattern_neighbours(source, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), n=module.Symbol("n"))
        fun = (
            module.integrate
            if operation == "integrate"
            else importlib.import_module(
                module.__name__ + ".integrals.meijerint"
            ).meijerint_indefinite
        )
        try:
            result = fun(eval(source, ns), ns["x"])
            return "ok", normalize(module.srepr(result))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_splitting_pattern_neighbours",
            source,
            operation,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (source, operation)
