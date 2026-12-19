"""Shared Lark callbacks preserve evaluated and held expression shapes."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from relational_display import assert_relational_display

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))
from _native_cases_data.printing.latex.latex_transformer import CASES

from just.capi.gen_capi_native_tests import call


@pytest.fixture(autouse=True)
def fresh_expression_caches():
    # Held expressions must not inherit assumption results cached by an
    # earlier evaluated case (SymPy's caches span evaluate contexts).
    sympy.core.cache.clear_cache()
    sympy_bela.core.cache.clear_cache()


def render_result(lib, result):
    if getattr(result, "is_Matrix", False):
        # SymPy's held MatMul printer can fail inside its assumptions engine
        # (e.g. Matrix([[1], [2]]) / 2). Check the exact held structure, then
        # compare printed forms with evaluation enabled only for rendering.
        structure = lib.srepr(result)
        with lib.evaluate(True):
            return structure, str(result)
    return str(result)


@pytest.mark.parametrize("evaluate", [True, False])
@pytest.mark.parametrize("name,args,kwargs", CASES)
def test_native_lark_rule(name, args, kwargs, evaluate):
    with sympy.evaluate(evaluate), sympy_bela.evaluate(evaluate):
        ours = call(sympy_bela, name, args, kwargs, render=lambda r: render_result(sympy_bela, r))
        reference = call(
            sympy, name, args, kwargs, render=lambda r: render_result(sympy, r)
        )
        assert_relational_display(ours, reference)
