"""Sequences (SeqPer, SeqFormula, RecursiveSeq, SeqAdd, SeqMul,
EmptySequence) against SymPy, on cases from SymPy's
sympy/series/tests/test_sequences.py and more."""

import json
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

PRELUDE = """
from {M}.series.sequences import (SeqExpr, SeqExprOp, RecursiveSeq, SeqAdd,
    SeqMul, SeqPer, SeqFormula, sequence)
x, y, z, n, m = symbols('x y z n m')
f = Function('f')
per = SeqPer((1, 2, 3), (n, 0, oo))
form = SeqFormula(n**2)
per_bou = SeqPer((1, 2), (n, 1, 5))
form_bou = SeqFormula(n**2, (6, 10))
form_bou2 = SeqFormula(n**2, (1, 5))
"""

RECURSIVE_SLICE = "RecursiveSeq(2*f(n - 1), f(n), n, [3], 2)[:4]"

CASES = [
    "SeqPer((1, n, 3), (x, 0, 5))",
    "SeqPer((n, m), (n, 0, oo))[1:7:2]",
    "SeqPer((1, 2, 3), (x, 0, 5)).coeff(4)",
    "SeqPer((1, 2), (n, 3, 1))",
    "SeqPer(((1, 2), 3), (x, 0, 5)).periodical",
    "SeqFormula(n**2, (n, 0, 5))",
    "SeqFormula(n**2, (n, 0, 5)).coeff(6)",
    "SeqFormula(m*n**2, (n, 0, oo)).free_symbols",
    "SeqFormula(n**2, (n, 0, m)).length",
    "SeqFormula(n**2, (n, 2, 7)).interval",
    "SeqFormula(n**2, (n, 2, 7)).variables",
    "SeqAdd(per, per_bou)",
    "SeqMul(per, per_bou)",
    "per + SeqPer((2, 3))",
    "per - form",
    "form * (per + form)",
    "S.EmptySequence - per",
    "per.coeff_mul(m)",
    "(per + form).coeff_mul(2)",
    "RecursiveSeq(f(n - 1) + f(n - 2), f(n), n, [0, 1])",
    "RecursiveSeq(f(n - 1) + f(n - 2), f(n), n, [0, 1]).coeff(10)",
    "RecursiveSeq(f(n - 1) + f(n - 2), f(n), n, [0, 1])[:8]",
    "RecursiveSeq(f(n - 1) + f(n - 2), f(n), n, [0, 1]).recurrence",
    "RecursiveSeq(f(n - 1) + f(n - 2), f(n), n, [0, 1]).interval",
    RECURSIVE_SLICE,
    "RecursiveSeq(f(n - 1) + 1, f(n), n, [7]).degree",
    "RecursiveSeq(f(n + 1), f(n), n)",
    "RecursiveSeq(f(n - 1), f(n), n, [1, 2])",
    "sequence(fibonacci(n)).find_linear_recurrence(20, gfvar=x)",
]


def show(M, r):
    if isinstance(r, (list, tuple)):
        return [show(M, t) for t in r]
    if isinstance(r, (set, frozenset)):
        return sorted(show(M, t) for t in r)
    return M.srepr(r) if hasattr(r, "args") else repr(r)


def run(M, expr):
    ns = public(M)
    exec(PRELUDE.format(M=M.__name__), ns)  # noqa: S102
    try:
        return show(M, eval(expr, ns))
    except (
        ValueError,
        TypeError,
        IndexError,
        NotImplementedError,
        AttributeError,
    ) as e:
        return type(e).__name__


MASTER = json.loads(
    Path(__file__)
    .with_name("data")
    .joinpath("sequence_alignment_local_master.json")
    .read_text()
)


@pytest.mark.parametrize("expr", CASES)
def test_same_as_sympy(expr, sympy_reference):
    case = ["sequences", expr]
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, expr))
    expected = json.loads(
        sympy_reference.expected(case, lambda: json.dumps(run(sympy, expr)))
    )
    if expr in MASTER:
        # #29030: retain the original case and exact old/reference output,
        # but adopt the correctly aligned period verified on pinned master.
        assert expected == MASTER[expr]["sympy114"]
        assert got == MASTER[expr]["master"]
    elif expr == RECURSIVE_SLICE:
        # Keep the original parity case and its captured reference output.
        # The corrected slice doubles the preceding term from 3.
        assert expected == ["Integer(3)", "Integer(24)", "Integer(12)", "Integer(24)"]
        assert got == ["Integer(3)", "Integer(6)", "Integer(12)", "Integer(24)"]
    else:
        assert got == expected


@pytest.mark.parametrize("start, terms", [(-3, [1, -1, -2, -2]), (2, [1, 4, 8, 13])])
def test_recursive_coeff_uses_absolute_recurrence_index(start, terms):
    from sympy_bela.sympy.series.sequences import RecursiveSeq

    n = sympy_bela.Symbol("n")
    f = sympy_bela.Function("f")
    seq = RecursiveSeq(f(n - 1) + n, f(n), n, [1], start)
    # A later query must not change any earlier term. The recurrence also
    # distinguishes evaluating n at the absolute index from its offset.
    for i in (1, 3, 1, 2, 0):
        assert seq.coeff(start + i) == terms[i]
