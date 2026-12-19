"""Both logarithm table terms use t; reciprocal t requires flipped parameters."""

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
        "log(x)",
        "log(x)**2",
        "log(x)**3",
        "log(x)*Heaviside(x-1)",
        "log(x)*Heaviside(1-x)",
    ],
)
def test_log_table_uses_original_argument(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        rewrite = importlib.import_module(
            module.__name__ + ".integrals.meijerint"
        )._rewrite1
        return normalize(module.srepr(rewrite(eval(source, ns), ns["x"])))

    expected = sympy_reference.expected_value(
        (
            "test_log_table_uses_original_argument",
            source,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, source


def test_direct_log_primitive_piecewise_matches(sympy_reference):
    def run(module):
        x = module.Symbol("x")
        fun = importlib.import_module(
            module.__name__ + ".integrals.meijerint"
        ).meijerint_indefinite
        return normalize(module.srepr(fun(module.log(x), x)))

    expected = sympy_reference.expected_value(
        ("test_direct_log_primitive_piecewise_matches",), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected
