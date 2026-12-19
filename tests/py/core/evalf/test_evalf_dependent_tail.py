"""Numerical coefficients inside unevaluated dependent tails stay numerical."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("assumption", ["negative", "positive", "real", "integer"])
@pytest.mark.parametrize(
    "source",
    [
        "sqrt(-n**2)",
        "Mul(I, -n, evaluate=False)",
        "Mul(2, I, -n, evaluate=False)",
        "Mul(-I, -n, evaluate=False)",
        "Add(I, Add(-n, 2, evaluate=False), evaluate=False)",
    ],
)
def test_evalf_rebuilds_dependent_tail(source, assumption):
    def run(M):
        ns = {name: getattr(M, name) for name in ["Mul", "Add", "I", "sqrt"]}
        ns["n"] = M.Symbol("n", **{assumption: True})
        e = eval(source, ns)
        return M.srepr(e.evalf(5)), M.srepr(e._eval_evalf(20))

    assert run(sympy_bela) == run(sympy)
