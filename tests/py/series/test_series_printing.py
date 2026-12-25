"""LaTeX and pretty printing of sequences, Fourier series and formal power
series against SymPy."""

import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_display import assert_relational_display, without_real_bounds

PRELUDE = """
from {M}.series.sequences import SeqAdd, SeqMul, SeqPer, SeqFormula
x, n, m = symbols('x n m')
"""

OBJECTS = [
    "SeqFormula(n**2, (n, 0, 5))",
    "SeqFormula(n**2, (n, 0, oo))",
    "SeqFormula(n**2, (n, -oo, 0))",
    "SeqFormula(n**2, (n, 0, m))",
    "SeqFormula(n**2, (n, 2, 4))",
    "SeqPer((1, 2), (n, 0, oo))",
    "SeqPer((1, 2, 3), (n, -oo, 0))",
    "SeqAdd(SeqFormula(n**2), SeqPer((1, 2)), evaluate=False)",
    "SeqMul(SeqFormula(n**2, (n, 0, 3)), SeqPer((1, 2), (n, 0, 3)), evaluate=False)",
    "S.EmptySequence",
    "fourier_series(x, (x, -pi, pi))",
    "fourier_series(x**2, (x, -pi, pi))",
    "fps(log(1 + x))",
    "fps(exp(x))",
]
# latex/pretty/upretty of these objects are pinned by SymPy's own
# test_latex.py and test_pretty.py (sequences, FourierSeries, FPS).
UPSTREAM_PRINTED = {
    "SeqFormula(n**2, (n, 0, oo))",
    "SeqFormula(n**2, (n, -oo, 0))",
    "SeqPer((1, 2), (n, 0, oo))",
    "fourier_series(x, (x, -pi, pi))",
    "fps(log(1 + x))",
}
CASES = [
    (p, o)
    for o in OBJECTS
    for p in ("latex", "pretty", "upretty", "str")
    if not (p != "str" and o in UPSTREAM_PRINTED)
    and not (p == "latex" and o == "SeqFormula(n**2, (n, 0, m))")
]


def run(M, printer, expr):
    ns = public(M)
    exec(PRELUDE.format(M=M.__name__), ns)  # noqa: S102
    e = eval(expr, ns)
    try:
        if printer == "latex":
            return M.latex(e)
        if printer == "pretty":
            return M.pretty(e, use_unicode=False)
        if printer == "upretty":
            return M.pretty(e, use_unicode=True)
        return str(e)
    except NotImplementedError:
        return "NotImplementedError"


@pytest.mark.parametrize("printer, expr", CASES)
def test_same_as_sympy(printer, expr, sympy_reference):
    case = ["series-printing", printer, expr]
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, printer, expr))
    text = sympy_reference.expected(case, lambda: json.dumps(run(sympy, printer, expr)))
    expected = json.loads(without_real_bounds(text))
    if printer == "str":
        assert_relational_display(got, expected)
    else:
        assert got == expected
