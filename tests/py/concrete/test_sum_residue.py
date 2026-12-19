"""Infinite sums of rational functions by residues (eval_sum_residue and
through Sum.doit): doubly and singly infinite, alternating, shifted,
with integer poles below the range: against SymPy."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from _native_case_types import E
from module_namespace import public

from just.capi.gen_capi_native_tests import call

CASES = [
    "eval_sum_residue(1/(x**2 + 1), (x, 0, oo))",
    "eval_sum_residue(1/(x**2 + 1), (x, S(2), oo))",
    "eval_sum_residue(1/(x**2 + 1), (x, S(-3), oo))",
    "eval_sum_residue(1/(x**2 - 1), (x, S(2), oo))",
    "eval_sum_residue(1/(x**4 + 4), (x, -oo, oo))",
    "eval_sum_residue(1/(x**2 + 1), (x, oo, 0))",
    "eval_sum_residue(1/(x**2 + y), (x, S(0), oo))",
    "eval_sum_residue(1/x**3, (x, S(1), oo))",
    "Sum(1/(x**2 + 4*x + 5), (x, -2, oo)).doit()",
]


def run(M, src):
    ns = public(M)
    from importlib import import_module

    ns["eval_sum_residue"] = import_module(
        M.__name__ + ".concrete.summations"
    ).eval_sum_residue
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"))
    try:
        r = eval(src, ns)
        return None if r is None else M.srepr(r)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_sum_residue(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("lim", ["(x, 0, oo)", "(x, -oo, oo)", "(x, 1, oo)"])
def test_eval_sum_residue_of_zero(lim):
    # The zero numerator's degree is -oo, so the degree test passes and the
    # sum is 0 (was None: the degree difference overflowed).
    op = "eval_sum_residue"
    assert call(sympy_bela, op, [E("S(0)"), E(lim)], {}) == call(
        sympy, op, [E("S(0)"), E(lim)], {}
    )
