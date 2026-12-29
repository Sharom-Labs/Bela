"""Mul._eval_is_integer compares denominators via is_gt. Where a denominator
has no number, SymPy raises and bela leaves the question open."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "1/(besselj(2,nan)*tan(x))",
        "1/(bessely(2,nan)*tan(x))",
        "1/(besseli(2,nan)*tan(x))",
        "1/(besselk(2,nan)*tan(x))",
        "1/(besselj(2,1)*tan(x))",
        "1/(besseli(2,1)*tan(x))",
        "1/(2*tan(x))",
        "1/(3*tan(x))",
        "1/(sqrt(2)*tan(x))",
    ],
)
@pytest.mark.parametrize("query", ["E.is_integer", "E.as_real_imag()"])
def test_mul_integer_numeric_comparison(source, query):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        ns["E"] = eval(source, ns)
        outcomes = []
        for _ in range(3):
            try:
                value = eval(query, ns)
                if isinstance(value, tuple):
                    value = tuple(module.srepr(p) for p in value)
                outcomes.append(("ok", value))
            except Exception as error:  # noqa: BLE001 - compare the error
                outcomes.append(("err", type(error).__name__))
        return outcomes

    ours, theirs = run(sympy_bela), run(sympy)
    if theirs[0][0] == "ok":
        assert ours == theirs, (source, query)
    elif query == "E.is_integer":
        assert ours == [("ok", None)] * 3
    else:
        assert [kind for kind, _ in ours] == ["ok"] * 3
        assert len({parts for _, parts in ours}) == 1
        assert ours[0][1][0].startswith("re(") and ours[0][1][1].startswith("im(")
